//! Złącze modułu WASM z wykonawcą wtyczek Hejka IM (opis – `docs/WTYCZKI.md`):
//! eksport `hejka_alloc(len) -> ptr` (miejsce na wiadomość programu), `hejka_message(ptr, len)`
//! (wiadomość JSON; moduł zwalnia bufor) i import `hejka.send(ptr, len)` (akcja JSON).

use std::cell::RefCell;

use crate::Client;
use crate::abi;

#[link(wasm_import_module = "hejka")]
unsafe extern "C" {
    fn send(ptr: *const u8, len: usize);
}

thread_local! {
    static CLIENT: RefCell<Client> = RefCell::new(Client::new());
}

fn emit(v: &serde_json::Value) {
    let text = v.to_string();
    // SAFETY: wskaźnik i długość opisują żywy bufor; program tylko czyta pamięć modułu.
    unsafe { send(text.as_ptr(), text.len()) };
}

/// Miejsce na wiadomość programu (`len` bajtów).
#[unsafe(no_mangle)]
pub extern "C" fn hejka_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len.max(1));
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Wiadomość programu w buforze z [`hejka_alloc`]; bufor jest tu zwalniany.
#[unsafe(no_mangle)]
pub extern "C" fn hejka_message(ptr: *mut u8, len: usize) {
    // SAFETY: bufor przydzielony przez `hejka_alloc` z pojemnością co najmniej `len`,
    // wypełniony przez program; przejmujemy go i zwalniamy.
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len.max(1)) };
    let Ok(msg) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return;
    };
    let Some(input) = abi::input(&msg) else {
        return;
    };
    let out = CLIENT.with(|c| c.borrow_mut().handle(input));
    for o in &out {
        emit(&abi::action_of(o));
    }
}
