//! Asks servers what the app wants to know (`App::fetches`), by the Mac's own URL loading.
//!
//! Only by HTTPS, or to this Mac. Nothing is kept between runs: no cookies, and no cache.

use std::cell::{OnceCell, RefCell};

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AllocAnyThread, define_class, msg_send};
use objc2_foundation::{
    NSData, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSObject, NSObjectProtocol, NSOperationQueue, NSString, NSTimer, NSURL, NSURLRequest, NSURLSession,
    NSURLSessionConfiguration, NSURLSessionDataDelegate, NSURLSessionDataTask, NSURLSessionDelegate, NSURLSessionTask, NSURLSessionTaskDelegate,
};
use rattleview::{Event, Fetch};

use crate::{send, shell};

/// The most that an answer can have, in bytes.
const MOST: usize = 10_000_000;

struct Call {
    fetch: Fetch,
    /// None in checks, which answer themselves.
    task: Option<Retained<NSURLSessionDataTask>>,
    data: Vec<u8>,
    answered: bool,
}

#[derive(Default)]
pub(crate) struct Web {
    calls: RefCell<Vec<Call>>,
    session: OnceCell<Retained<NSURLSession>>,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop. It holds nothing, and what it
    // calls is only there on the main thread, whose queue the session uses.
    #[unsafe(super(NSObject))]
    #[name = "RattleViewWebDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl NSURLSessionDelegate for Delegate {}

    unsafe impl NSURLSessionTaskDelegate for Delegate {
        /// A key in a header or a body is for the server that the app named, and no other.
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirected(&self, _session: &NSURLSession, task: &NSURLSessionTask, _response: &NSHTTPURLResponse, request: &NSURLRequest, go: &DynBlock<dyn Fn(*mut NSURLRequest)>) {
            let to = request.URL();
            let host = |url: Option<Retained<NSURL>>| url.and_then(|url| url.host()).map(|host| host.to_string());
            let is_same = host(to.clone()) == host(task.originalRequest().and_then(|request| request.URL()));
            let is_plain = shell().is_some_and(|shell| shell.web.is_plain(task));
            let goes = to.is_some_and(|to| is_allowed(&to)) && (is_same || is_plain);
            go.call((if goes { std::ptr::from_ref(request).cast_mut() } else { std::ptr::null_mut() },));
        }

        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn completed(&self, _session: &NSURLSession, task: &NSURLSessionTask, error: Option<&NSError>) {
            if let Some(shell) = shell() {
                shell.web.completed(task, error);
            }
        }
    }

    unsafe impl NSURLSessionDataDelegate for Delegate {
        #[unsafe(method(URLSession:dataTask:didReceiveData:))]
        fn received(&self, _session: &NSURLSession, task: &NSURLSessionDataTask, data: &NSData) {
            if let Some(shell) = shell() {
                shell.web.received(task, data);
            }
        }
    }
);

fn is_allowed(url: &NSURL) -> bool {
    let part = |part: Option<Retained<NSString>>| part.map(|part| part.to_string().to_lowercase()).unwrap_or_default();
    let host = part(url.host());
    match part(url.scheme()).as_str() {
        "https" => !host.is_empty(),
        "http" => host == "localhost" || host == "127.0.0.1",
        _ => false,
    }
}

/// The request for the Mac, or why there can't be one.
fn request(fetch: &Fetch) -> Result<Retained<NSMutableURLRequest>, String> {
    if fetch.url.trim().is_empty() {
        return Err("The address is empty.".into());
    }
    let url = NSURL::URLWithString(&NSString::from_str(&fetch.url)).ok_or_else(|| format!("This isn\u{2019}t a web address: {}", fetch.url))?;
    if !is_allowed(&url) {
        return Err(format!("An address has to start with https://, and this doesn\u{2019}t: {}", fetch.url));
    }
    let request = NSMutableURLRequest::requestWithURL(&url);
    for header in &fetch.headers {
        // A line's end would begin a header that the app didn't mean.
        if header.name.is_empty() || !header.name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) || header.value.contains(char::is_control) {
            return Err(format!("This can\u{2019}t be a header: {}", header.name));
        }
        request.setValue_forHTTPHeaderField(Some(&NSString::from_str(&header.value)), &NSString::from_str(&header.name));
    }
    if let Some(body) = &fetch.body {
        request.setHTTPMethod(&NSString::from_str("POST"));
        request.setHTTPBody(Some(&NSData::with_bytes(body.as_bytes())));
    }
    Ok(request)
}

/// An answer's text, if it is one. A byte order mark before it says how it's written, and is no part of it:
/// `Json::read` and most other readers would refuse the text for it.
fn text(mut data: Vec<u8>) -> Option<String> {
    if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        data.drain(..3);
    }
    String::from_utf8(data).ok()
}

/// Sends an event once what happens now is done.
fn send_later(event: Event) {
    let event = RefCell::new(Some(event));
    let block = RcBlock::new(move |_| {
        if let Some(event) = event.take() {
            send(event);
        }
    });
    // SAFETY: the block runs on this thread, the main one, which has the timer.
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.0, false, &block) };
}

impl Web {
    /// Asks what is new, and gives up what is gone. In checks it asks nobody.
    pub(crate) fn show(&self, wanted: Vec<Fetch>, is_checked: bool) {
        // Not borrowed while the Mac's own code runs.
        let (stay, gone): (Vec<Call>, Vec<Call>) = self.calls.take().into_iter().partition(|call| wanted.contains(&call.fetch));
        self.calls.replace(stay);
        for task in gone.iter().filter(|call| !call.answered).filter_map(|call| call.task.as_ref()) {
            task.cancel();
        }
        for fetch in wanted {
            if self.calls.borrow().iter().any(|call| call.fetch == fetch) {
                continue;
            }
            let mut call = Call { fetch, task: None, data: Vec::new(), answered: false };
            if !is_checked {
                match request(&call.fetch) {
                    Ok(request) => {
                        let task = self.session().dataTaskWithRequest(&request);
                        task.resume();
                        call.task = Some(task);
                    }
                    Err(message) => {
                        call.answered = true;
                        send_later(Event::Failed { id: call.fetch.id, message });
                    }
                }
            }
            self.calls.borrow_mut().push(call);
        }
    }

    fn session(&self) -> &NSURLSession {
        self.session.get_or_init(|| {
            let settings = NSURLSessionConfiguration::ephemeralSessionConfiguration();
            // SAFETY: NSObject's init.
            let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
            // SAFETY: the session keeps its delegate.
            unsafe { NSURLSession::sessionWithConfiguration_delegate_delegateQueue(&settings, Some(ProtocolObject::from_ref(&*delegate)), Some(&NSOperationQueue::mainQueue())) }
        })
    }

    fn with<T>(&self, task: &NSURLSessionTask, then: impl FnOnce(&mut Call) -> T) -> Option<T> {
        let id = task.taskIdentifier();
        self.calls.borrow_mut().iter_mut().find(|call| !call.answered && call.task.as_ref().is_some_and(|task| task.taskIdentifier() == id)).map(then)
    }

    /// Whether it says nothing that is only for the server that it asks.
    fn is_plain(&self, task: &NSURLSessionTask) -> bool {
        self.with(task, |call| call.fetch.body.is_none() && call.fetch.headers.is_empty()).unwrap_or(false)
    }

    fn received(&self, task: &NSURLSessionTask, data: &NSData) {
        let data = data.to_vec();
        let too_large = self.with(task, |call| {
            let is_too_large = call.data.len() + data.len() > MOST;
            if is_too_large {
                call.answered = true;
                call.data = Vec::new();
            } else {
                call.data.extend(data);
            }
            is_too_large.then_some(call.fetch.id)
        });
        if let Some(id) = too_large.flatten() {
            task.cancel();
            send(Event::Failed { id, message: "The answer is too large.".into() });
        }
    }

    /// The app may have given up on it, and then nobody waits for this.
    fn completed(&self, task: &NSURLSessionTask, error: Option<&NSError>) {
        let Some((id, data)) = self.with(task, |call| {
            call.answered = true;
            (call.fetch.id, std::mem::take(&mut call.data))
        }) else {
            return;
        };
        let status = task.response().and_then(|response| response.downcast::<NSHTTPURLResponse>().ok()).map_or(0, |response| response.statusCode());
        send(match (error, text(data)) {
            (Some(error), _) => Event::Failed { id, message: error.localizedDescription().to_string() },
            (None, Some(text)) => Event::Fetched { id, status: u32::try_from(status).unwrap_or(0), text },
            (None, None) => Event::Failed { id, message: "The answer isn\u{2019}t text.".into() },
        });
    }

    /// The addresses that wait for an answer.
    pub(crate) fn open(&self) -> Vec<Fetch> {
        self.calls.borrow().iter().filter(|call| !call.answered).map(|call| call.fetch.clone()).collect()
    }

    /// For checks: answers as the server would. Why it can't, if so.
    pub(crate) fn answer(&self, event: Event) -> Result<(), String> {
        let (Event::Fetched { id, .. } | Event::Failed { id, .. }) = event else { return Err("no answer".into()) };
        let fetch = {
            let mut calls = self.calls.borrow_mut();
            let call = calls.iter_mut().find(|call| !call.answered && call.fetch.id == id).ok_or("the app asks no server that, or has its answer")?;
            call.answered = true;
            call.fetch.clone()
        };
        request(&fetch)?;
        send(event);
        Ok(())
    }

    /// For checks, as they open the app again.
    pub(crate) fn clear(&self) {
        self.calls.take();
    }
}

#[cfg(test)]
mod tests {
    use super::text;

    #[test]
    fn a_byte_order_mark_is_no_part_of_the_text() {
        assert_eq!(text(b"\xEF\xBB\xBF{}".to_vec()).as_deref(), Some("{}"));
        assert_eq!(text(b"\xEF\xBB\xBF".to_vec()).as_deref(), Some(""));
        // Only the first, and only a whole one.
        assert_eq!(text("\u{feff}\u{feff}a".into()).as_deref(), Some("\u{feff}a"));
        assert_eq!(text(b"\xEF\xBBa".to_vec()), None);
        assert_eq!(text("na\u{ef}ve".into()).as_deref(), Some("na\u{ef}ve"));
        assert_eq!(text(vec![0xFF, 0xFE, 0x41, 0x00]), None);
    }
}
