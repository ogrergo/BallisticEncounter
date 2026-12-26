//! Connexion au serveur du duel en ligne.
//!
//! Dans le navigateur, une WebSocket gérée par le plugin `web/net.js`. En
//! natif, le jeu en ligne n'est pas disponible (connexion aussitôt perdue).

use ballistic_proto::{ClientMsg, ServerMsg};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetState {
    Connecting,
    Open,
    /// Coupée : `web/net.js` essaie de reprendre notre place dans le salon.
    Reconnecting,
    /// Fermée ou perdue.
    Lost,
}

/// Une connexion au serveur. Une seule à la fois.
pub struct Net(());

impl Net {
    /// Adresse du serveur configurée pour cette page, si elle existe.
    pub fn server_url() -> Option<String> {
        let url = imp::server_url();
        (!url.is_empty()).then_some(url)
    }

    /// Pseudo mémorisé lors d'une visite précédente (vide sinon).
    pub fn load_name() -> String {
        imp::load_name()
    }

    /// Mémorise le pseudo pour les prochaines visites.
    pub fn save_name(name: &str) {
        imp::save_name(name)
    }

    /// Langue mémorisée : vrai pour l'anglais. La première fois, celle du
    /// navigateur (français si elle commence par « fr », sinon anglais).
    pub fn load_english() -> bool {
        imp::load_english()
    }

    /// Mémorise la langue pour les prochaines visites.
    pub fn save_english(on: bool) {
        imp::save_english(on)
    }

    pub fn connect(url: &str) -> Self {
        imp::connect(url);
        Self(())
    }

    /// Reprend la place qu'on avait dans un salon juste avant (page rechargée
    /// ou rouverte), s'il y en avait une.
    pub fn resume(url: &str) -> Option<Self> {
        imp::resume(url).then_some(Self(()))
    }

    /// Jeton de notre ancienne place dans le salon `code`, si on en avait une.
    pub fn saved_token(code: &str) -> Option<String> {
        let token = imp::load_token(code);
        (!token.is_empty()).then_some(token)
    }

    pub fn state(&self) -> NetState {
        match imp::state() {
            1 => NetState::Connecting,
            2 => NetState::Open,
            4 => NetState::Reconnecting,
            _ => NetState::Lost,
        }
    }

    pub fn send(&self, msg: &ClientMsg) {
        imp::send(&msg.to_json());
    }

    /// Messages reçus depuis le dernier appel (les illisibles sont ignorés).
    pub fn poll(&self) -> Vec<ServerMsg> {
        self.poll_aged().into_iter().map(|(_, m)| m).collect()
    }

    /// Comme `poll`, avec l'âge de chaque message (s depuis son arrivée).
    /// Onglet caché, le jeu ne tourne plus mais les messages arrivent : leur
    /// âge dit depuis quand le serveur attend.
    pub fn poll_aged(&self) -> Vec<(f64, ServerMsg)> {
        std::iter::from_fn(|| {
            let age = imp::next_age();
            imp::next().map(|text| (age, text))
        })
        .filter_map(|(age, text)| Some((age, ServerMsg::from_json(&text)?)))
        .collect()
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        imp::close();
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn net_server_url(ptr: *mut u8, cap: u32) -> u32;
        fn net_connect(ptr: *const u8, len: u32);
        fn net_resume(ptr: *const u8, len: u32) -> u32;
        fn net_load_token(code: *const u8, len: u32, ptr: *mut u8, cap: u32) -> u32;
        fn net_send(ptr: *const u8, len: u32);
        fn net_state() -> i32;
        fn net_next_len() -> i32;
        fn net_next_age() -> f64;
        fn net_take(ptr: *mut u8);
        fn net_close();
        fn net_load_name(ptr: *mut u8, cap: u32) -> u32;
        fn net_save_name(ptr: *const u8, len: u32);
        fn net_load_lang() -> u32;
        fn net_save_lang(english: u32);
    }

    pub fn load_english() -> bool {
        unsafe { net_load_lang() == 1 }
    }

    pub fn save_english(on: bool) {
        unsafe { net_save_lang(u32::from(on)) }
    }

    pub fn load_name() -> String {
        let mut buf = vec![0u8; 256];
        let len = unsafe { net_load_name(buf.as_mut_ptr(), buf.len() as u32) };
        buf.truncate(len as usize);
        String::from_utf8(buf).unwrap_or_default()
    }

    pub fn save_name(name: &str) {
        unsafe { net_save_name(name.as_ptr(), name.len() as u32) }
    }

    pub fn server_url() -> String {
        let mut buf = vec![0u8; 512];
        let len = unsafe { net_server_url(buf.as_mut_ptr(), buf.len() as u32) };
        buf.truncate(len as usize);
        String::from_utf8(buf).unwrap_or_default()
    }

    pub fn connect(url: &str) {
        unsafe { net_connect(url.as_ptr(), url.len() as u32) }
    }

    pub fn resume(url: &str) -> bool {
        unsafe { net_resume(url.as_ptr(), url.len() as u32) == 1 }
    }

    pub fn load_token(code: &str) -> String {
        let mut buf = vec![0u8; 64];
        let len = unsafe {
            net_load_token(
                code.as_ptr(),
                code.len() as u32,
                buf.as_mut_ptr(),
                buf.len() as u32,
            )
        };
        buf.truncate(len as usize);
        String::from_utf8(buf).unwrap_or_default()
    }

    pub fn send(text: &str) {
        unsafe { net_send(text.as_ptr(), text.len() as u32) }
    }

    pub fn state() -> i32 {
        unsafe { net_state() }
    }

    pub fn next_age() -> f64 {
        unsafe { net_next_age() }
    }

    pub fn next() -> Option<String> {
        let len = unsafe { net_next_len() };
        if len < 0 {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        unsafe { net_take(buf.as_mut_ptr()) };
        String::from_utf8(buf).ok()
    }

    pub fn close() {
        unsafe { net_close() }
    }

    /// Version attendue par `web/net.js` (vérifiée au chargement par gl.js).
    #[no_mangle]
    pub extern "C" fn ballistic_net_crate_version() -> u32 {
        4
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    pub fn server_url() -> String {
        String::new()
    }
    pub fn connect(_url: &str) {}
    pub fn resume(_url: &str) -> bool {
        false
    }
    pub fn load_token(_code: &str) -> String {
        String::new()
    }
    pub fn send(_text: &str) {}
    pub fn state() -> i32 {
        3
    }
    pub fn next_age() -> f64 {
        0.0
    }
    pub fn next() -> Option<String> {
        None
    }
    pub fn close() {}
    pub fn load_name() -> String {
        String::new()
    }
    pub fn save_name(_name: &str) {}
    pub fn load_english() -> bool {
        false
    }
    pub fn save_english(_on: bool) {}
}
