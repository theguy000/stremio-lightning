//! macOS Apple Event handler for `stremio://`, `magnet:`, `.torrent`, and local media opens.
//! Registers directly with `NSAppleEventManager` so it coexists with winit's `NSApplicationDelegate`.

#[cfg(target_os = "macos")]
mod imp {
    use std::sync::{Arc, Mutex, OnceLock};

    use objc2::rc::Retained;
    use objc2::runtime::NSObject;
    use objc2::{define_class, msg_send, sel, AnyThread};
    use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSURL};

    type Handler = Arc<dyn Fn(Vec<String>) + Send + Sync>;

    const K_INTERNET_EVENT_CLASS: u32 = u32::from_be_bytes(*b"GURL");
    const K_AE_GET_URL: u32 = u32::from_be_bytes(*b"GURL");
    const K_CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
    const K_AE_OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
    const KEY_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
    const TYPE_FILE_URL: u32 = u32::from_be_bytes(*b"furl");

    struct State {
        handler: Mutex<Option<Handler>>,
        pending: Mutex<Vec<Vec<String>>>,
    }

    static STATE: OnceLock<State> = OnceLock::new();
    // Retain the Objective-C handler object for the lifetime of the process.
    static REGISTERED: OnceLock<usize> = OnceLock::new();

    fn state() -> &'static State {
        STATE.get_or_init(|| State {
            handler: Mutex::new(None),
            pending: Mutex::new(Vec::new()),
        })
    }

    fn deliver(targets: Vec<String>) {
        if targets.is_empty() {
            return;
        }
        let st = state();
        if let Some(handler) = st.handler.lock().unwrap().clone() {
            handler(targets);
        } else {
            st.pending.lock().unwrap().push(targets);
        }
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "StremioLightningAppleEventHandler"]
        struct AppleEventHandler;

        impl AppleEventHandler {
            #[unsafe(method(handleGetURL:withReplyEvent:))]
            fn handle_get_url(
                &self,
                event: &NSAppleEventDescriptor,
                _reply: &NSAppleEventDescriptor,
            ) {
                let desc: Option<Retained<NSAppleEventDescriptor>> =
                    unsafe { msg_send![event, paramDescriptorForKeyword: KEY_DIRECT_OBJECT] };
                if let Some(desc) = desc {
                    if let Some(url) = desc.stringValue() {
                        let s = url.to_string();
                        if !s.is_empty() {
                            deliver(vec![s]);
                        }
                    }
                }
            }

            #[unsafe(method(handleOpenDocuments:withReplyEvent:))]
            fn handle_open_documents(
                &self,
                event: &NSAppleEventDescriptor,
                _reply: &NSAppleEventDescriptor,
            ) {
                let list: Option<Retained<NSAppleEventDescriptor>> =
                    unsafe { msg_send![event, paramDescriptorForKeyword: KEY_DIRECT_OBJECT] };
                let Some(list) = list else {
                    return;
                };
                let count = list.numberOfItems();
                let mut targets = Vec::new();
                for idx in 1..=count {
                    let Some(item) = list.descriptorAtIndex(idx) else {
                        continue;
                    };
                    let coerced: Option<Retained<NSAppleEventDescriptor>> =
                        unsafe { msg_send![&*item, coerceToDescriptorType: TYPE_FILE_URL] };
                    let coerced = coerced.unwrap_or(item);
                    if let Some(raw) = coerced.stringValue() {
                        if let Some(url) = NSURL::URLWithString(&raw) {
                            if let Some(path) = url.path() {
                                targets.push(path.to_string());
                                continue;
                            }
                        }
                        let s = raw.to_string();
                        if !s.is_empty() {
                            targets.push(s);
                        }
                    }
                }
                deliver(targets);
            }
        }
    );

    impl AppleEventHandler {
        fn new() -> Retained<Self> {
            unsafe { msg_send![Self::alloc(), init] }
        }
    }

    pub fn install() {
        REGISTERED.get_or_init(|| {
            let handler = AppleEventHandler::new();
            let manager = NSAppleEventManager::sharedAppleEventManager();
            unsafe {
                let _: () = msg_send![
                    &*manager,
                    setEventHandler: &*handler,
                    andSelector: sel!(handleGetURL:withReplyEvent:),
                    forEventClass: K_INTERNET_EVENT_CLASS,
                    andEventID: K_AE_GET_URL,
                ];
                let _: () = msg_send![
                    &*manager,
                    setEventHandler: &*handler,
                    andSelector: sel!(handleOpenDocuments:withReplyEvent:),
                    forEventClass: K_CORE_EVENT_CLASS,
                    andEventID: K_AE_OPEN_DOCUMENTS,
                ];
            }
            Retained::into_raw(handler) as usize
        });
    }

    pub fn set_handler(on_targets: impl Fn(Vec<String>) + Send + Sync + 'static) {
        let handler: Handler = Arc::new(on_targets);
        let st = state();
        *st.handler.lock().unwrap() = Some(handler.clone());
        let queued = std::mem::take(&mut *st.pending.lock().unwrap());
        for batch in queued {
            handler(batch);
        }
    }
}

#[cfg(target_os = "macos")]
pub use imp::{install, set_handler};

#[cfg(not(target_os = "macos"))]
pub fn install() {}

#[cfg(not(target_os = "macos"))]
pub fn set_handler(_on_targets: impl Fn(Vec<String>) + Send + Sync + 'static) {}
