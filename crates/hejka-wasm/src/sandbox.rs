//! Piaskownica modułu WASM wtyczki (`wasmi`, interpreter – działa także na Androidzie).
//!
//! Moduł nie dostaje nic poza jedną funkcją `hejka.send(ptr, len)` – bez plików, sieci, zegara
//! i WASI; brak innego importu kończy wczytanie błędem. Każde wywołanie ma limit „paliwa”
//! (instrukcji), pamięć modułu ma limit, a wiadomości wtyczki – limit liczby i rozmiaru.
//! Pułapka (błąd w module) albo przekroczenie limitu kończy pracę instancji – stan modułu
//! nie jest już pewny, więc wołający ją porzuca.

use hejka_core::tr;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;
use sha2::{Digest, Sha256};
use wasmi::{
    Caller, Config, Engine, Extern, Instance as WasmInstance, Linker, Memory, Module, Store,
    StoreLimits, StoreLimitsBuilder, TypedFunc,
};

/// Najnowsza wersja protokołu wiadomości wtyczek protokołowych.
pub const API: u64 = 3;
/// Najstarsza obsługiwana wersja (moduły API 1 działają bez zmian).
pub const MIN_API: u64 = 1;

/// Limity piaskownicy.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Największy moduł `.wasm` (bajty).
    pub module: usize,
    /// Największa pamięć modułu (bajty).
    pub memory: usize,
    /// Paliwo na jedno wywołanie (mniej więcej liczba instrukcji; ~3,5 mln na 1 ms w wydaniu).
    pub fuel: u64,
    /// Najwięcej wiadomości wtyczki w odpowiedzi na jedną wiadomość programu.
    pub actions: usize,
    /// Największa wiadomość wtyczki (bajty JSON).
    pub action_size: usize,
    /// Największa wiadomość programu do wtyczki.
    pub message_size: usize,
    /// Największa odpowiedź `http-request` (bajty; opis dodatku: `http.max_response`, od 0.9.21).
    pub http: usize,
}

/// Najwięcej, ile może podać `http.max_response`: odpowiedź idzie do wtyczki w całości (base64
/// w JSON), więc musi zmieścić się kilka razy w pamięci modułu. Większe pliki – `save`.
pub const HTTP_LIMIT: usize = 16 * 1024 * 1024;

impl Limits {
    /// Limity dla wtyczki z odpowiedziami HTTP do `http` bajtów: większa wiadomość do wtyczki
    /// i pamięć modułu (base64, rozkodowana treść i drzewo JSON).
    pub fn with_http(mut self, http: usize) -> Self {
        let http = http.clamp(self.http, HTTP_LIMIT);
        let message = http / 3 * 4 + 64 * 1024;
        if message > self.message_size {
            self.memory += 4 * (message - self.message_size);
            self.message_size = message;
        }
        self.http = http;
        self
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            module: 16 * 1024 * 1024,
            memory: 64 * 1024 * 1024,
            // Ok. 1,5 s pracy – wyłapuje pętlę bez końca, a mieści listę 10 000 kontaktów GG
            // (3000 kontaktów z opisami to ok. 0,43 mld).
            fuel: 5_000_000_000,
            // Stany całej listy kontaktów mogą przyjść w jednym zdarzeniu.
            actions: 16_384,
            // Plik użytkownika (`save-file`, `open-file-reply`, do 4 MiB) z zapasem na znaki
            // ucieczki JSON.
            action_size: 6 * 1024 * 1024,
            message_size: 6 * 1024 * 1024,
            http: 1024 * 1024,
        }
    }
}

/// Błąd wtyczki – tekst dla użytkownika.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginError {
    /// Moduł nie daje się wczytać (format, importy, eksporty, rozmiar).
    Load(String),
    /// Moduł przekroczył limit czasu wykonania (pętla bez końca).
    Hung,
    /// Błąd w module (pułapka) albo przekroczony limit pamięci lub wiadomości.
    Crashed(String),
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PluginError::Load(e) => {
                f.write_str(&tr!("nie można wczytać modułu: {error}", error = e))
            }
            PluginError::Hung => f.write_str(&tr!("wtyczka przestała odpowiadać (limit czasu)")),
            PluginError::Crashed(e) => f.write_str(&tr!("błąd wtyczki: {error}", error = e)),
        }
    }
}

struct Host {
    limits: StoreLimits,
    max_actions: usize,
    max_size: usize,
    out: Vec<Value>,
    /// Powód przekroczenia limitu wiadomości (pułapka z hosta).
    violation: Option<String>,
}

/// Instancja modułu wtyczki.
pub struct Instance {
    store: Store<Host>,
    memory: Memory,
    alloc: TypedFunc<i32, i32>,
    message: TypedFunc<(i32, i32), ()>,
    limits: Limits,
    dead: bool,
}

fn host_send(mut caller: Caller<'_, Host>, ptr: i32, len: i32) -> Result<(), wasmi::Error> {
    let fail = |caller: &mut Caller<'_, Host>, why: String| {
        caller.data_mut().violation = Some(why.clone());
        Err(wasmi::Error::new(why))
    };
    let (Ok(ptr), Ok(len)) = (usize::try_from(ptr), usize::try_from(len)) else {
        return fail(&mut caller, tr!("zły wskaźnik wiadomości"));
    };
    let (max_size, max_actions, count) = {
        let h = caller.data();
        (h.max_size, h.max_actions, h.out.len())
    };
    if len > max_size {
        return fail(
            &mut caller,
            tr!("wiadomość większa niż {max} B", max = max_size),
        );
    }
    if count >= max_actions {
        return fail(&mut caller, tr!("zbyt wiele wiadomości naraz"));
    }
    let Some(Extern::Memory(mem)) = caller.get_export("memory") else {
        return fail(&mut caller, tr!("moduł bez pamięci"));
    };
    let mut buf = vec![0u8; len];
    if mem.read(&caller, ptr, &mut buf).is_err() {
        return fail(&mut caller, tr!("wiadomość poza pamięcią modułu"));
    }
    match serde_json::from_slice::<Value>(&buf) {
        Ok(v) => {
            caller.data_mut().out.push(v);
            Ok(())
        }
        Err(_) => fail(&mut caller, tr!("wiadomość nie jest poprawnym JSON")),
    }
}

/// Skompilowany moduł z silnikiem. Nie ma stanu wtyczki – ten ma każda instancja osobno.
struct Compiled {
    engine: Engine,
    module: Module,
}

type Slot = Arc<OnceLock<Result<Compiled, PluginError>>>;

/// Ile skompilowanych modułów zostaje w pamięci (sieci z wtyczek w użyciu jest zwykle kilka).
const KEPT_MODULES: usize = 4;

/// Ostatnio używane moduły według skrótu treści: drugie konto sieci i ponowne połączenie nie
/// kompilują modułu od nowa, a nowa wersja wtyczki ma inny skrót.
static MODULES: Mutex<Vec<([u8; 32], Slot)>> = Mutex::new(Vec::new());

/// Skompilowany moduł z pamięci albo z `wasm`. Gdy ten sam moduł kompiluje już inny wątek – czeka.
fn compiled(wasm: &[u8]) -> Slot {
    let key: [u8; 32] = Sha256::digest(wasm).into();
    let slot = {
        let mut kept = MODULES.lock().unwrap_or_else(|p| p.into_inner());
        let at = kept.iter().position(|(k, _)| *k == key);
        let entry = at.map_or_else(|| (key, Slot::default()), |i| kept.remove(i));
        let slot = entry.1.clone();
        kept.push(entry);
        if kept.len() > KEPT_MODULES {
            kept.remove(0);
        }
        slot
    };
    slot.get_or_init(|| {
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm).map_err(|e| PluginError::Load(e.to_string()))?;
        Ok(Compiled { engine, module })
    });
    slot
}

/// Kompiluje moduł na zapas (w tle przy starcie programu); błąd pokaże dopiero [`Instance::new`].
pub fn prepare(wasm: &[u8], limits: Limits) {
    if check(wasm, limits).is_ok() {
        compiled(wasm);
    }
}

fn check(wasm: &[u8], limits: Limits) -> Result<(), PluginError> {
    if wasm.len() > limits.module {
        return Err(PluginError::Load(tr!(
            "moduł większy niż {max} MiB",
            max = limits.module / (1024 * 1024)
        )));
    }
    // Tylko binarny format WASM (bez tekstowego, nawet gdy `wasmi` go rozumie).
    if !wasm.starts_with(b"\0asm") {
        return Err(PluginError::Load(tr!("to nie jest moduł WASM")));
    }
    Ok(())
}

impl Instance {
    /// Wczytuje i uruchamia moduł. Wymagane eksporty: `memory`, `hejka_alloc`, `hejka_message`.
    pub fn new(wasm: &[u8], limits: Limits) -> Result<Self, PluginError> {
        check(wasm, limits)?;
        match compiled(wasm).get() {
            Some(Ok(c)) => Self::from_module(&c.engine, &c.module, limits),
            Some(Err(e)) => Err(e.clone()),
            None => Err(PluginError::Load(tr!("moduł nieskompilowany"))),
        }
    }

    fn from_module(engine: &Engine, module: &Module, limits: Limits) -> Result<Self, PluginError> {
        let host = Host {
            limits: StoreLimitsBuilder::new()
                .memory_size(limits.memory)
                .instances(1)
                .memories(1)
                .tables(4)
                .table_elements(100_000)
                .build(),
            max_actions: limits.actions,
            max_size: limits.action_size,
            out: Vec::new(),
            violation: None,
        };
        let mut store = Store::new(engine, host);
        store.limiter(|h| &mut h.limits);
        store
            .set_fuel(limits.fuel)
            .map_err(|e| PluginError::Load(e.to_string()))?;
        let mut linker = <Linker<Host>>::new(engine);
        linker
            .func_wrap("hejka", "send", host_send)
            .map_err(|e| PluginError::Load(e.to_string()))?;
        let instance: WasmInstance = linker
            .instantiate_and_start(&mut store, module)
            .map_err(|e| PluginError::Load(e.to_string()))?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or_else(|| PluginError::Load(tr!("brak eksportu „memory”")))?;
        let alloc = instance
            .get_typed_func::<i32, i32>(&store, "hejka_alloc")
            .map_err(|_| PluginError::Load(tr!("brak funkcji „hejka_alloc(i32) -> i32”")))?;
        let message = instance
            .get_typed_func::<(i32, i32), ()>(&store, "hejka_message")
            .map_err(|_| PluginError::Load(tr!("brak funkcji „hejka_message(i32, i32)”")))?;
        Ok(Self {
            store,
            memory,
            alloc,
            message,
            limits,
            dead: false,
        })
    }

    fn fail(&mut self, e: wasmi::Error) -> PluginError {
        self.dead = true;
        if let Some(v) = self.store.data_mut().violation.take() {
            return PluginError::Crashed(v);
        }
        if e.as_trap_code() == Some(wasmi::TrapCode::OutOfFuel) {
            PluginError::Hung
        } else {
            PluginError::Crashed(e.to_string())
        }
    }

    /// Przekazuje wiadomość programu; zwraca wiadomości wtyczki wysłane w trakcie.
    pub fn deliver(&mut self, msg: &Value) -> Result<Vec<Value>, PluginError> {
        if self.dead {
            return Err(PluginError::Crashed(tr!("wtyczka już nie działa")));
        }
        let bytes = msg.to_string().into_bytes();
        if bytes.len() > self.limits.message_size {
            // Wiadomość programu – nie wina wtyczki; nie zabija instancji.
            return Err(PluginError::Crashed(tr!("za duża wiadomość dla wtyczki")));
        }
        let len = i32::try_from(bytes.len())
            .map_err(|_| PluginError::Crashed(tr!("za duża wiadomość")))?;
        self.store
            .set_fuel(self.limits.fuel)
            .map_err(|e| PluginError::Crashed(e.to_string()))?;
        self.store.data_mut().out.clear();
        let ptr = match self.alloc.call(&mut self.store, len) {
            Ok(p) => p,
            Err(e) => return Err(self.fail(e)),
        };
        let Ok(offset) = usize::try_from(ptr) else {
            self.dead = true;
            return Err(PluginError::Crashed(tr!("zły wskaźnik bufora")));
        };
        if self.memory.write(&mut self.store, offset, &bytes).is_err() {
            self.dead = true;
            return Err(PluginError::Crashed(tr!("bufor poza pamięcią modułu")));
        }
        if let Err(e) = self.message.call(&mut self.store, (ptr, len)) {
            return Err(self.fail(e));
        }
        Ok(std::mem::take(&mut self.store.data_mut().out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Moduł próbny: `hejka_alloc` zwraca stały adres, `hejka_message` odsyła otrzymaną
    /// wiadomość, a dla wiadomości zaczynającej się od wybranych znaków robi rzeczy złe.
    const ECHO: &str = r#"
    (module
      (import "hejka" "send" (func $send (param i32 i32)))
      (memory (export "memory") 2 64)
      (func (export "hejka_alloc") (param i32) (result i32) (i32.const 1024))
      (func (export "hejka_message") (param $p i32) (param $n i32)
        ;; '{' 'x' ... – pętla bez końca
        (if (i32.eq (i32.load8_u offset=2 (local.get $p)) (i32.const 120))
          (then (loop $l (br $l))))
        ;; '{' 'y' ... – pułapka
        (if (i32.eq (i32.load8_u offset=2 (local.get $p)) (i32.const 121))
          (then unreachable))
        ;; '{' 'z' ... – rośnie pamięć ponad limit (wynik -1, potem pułapka)
        (if (i32.eq (i32.load8_u offset=2 (local.get $p)) (i32.const 122))
          (then (if (i32.lt_s (memory.grow (i32.const 60)) (i32.const 0)) (then unreachable))))
        ;; '{' 'w' ... – wysyła spoza pamięci
        (if (i32.eq (i32.load8_u offset=2 (local.get $p)) (i32.const 119))
          (then (call $send (i32.const 2000000) (i32.const 10))))
        ;; '{' 'v' ... – zbyt wiele wiadomości
        (if (i32.eq (i32.load8_u offset=2 (local.get $p)) (i32.const 118))
          (then (loop $m (call $send (local.get $p) (local.get $n)) (br $m))))
        (call $send (local.get $p) (local.get $n)))
    )"#;

    /// Moduł z tekstu WAT (testy; `Instance::new` przyjmuje tylko format binarny).
    fn load(src: &str, limits: Limits) -> Result<Instance, PluginError> {
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, src).unwrap();
        Instance::from_module(&engine, &module, limits)
    }

    fn echo(limits: Limits) -> Instance {
        load(ECHO, limits).unwrap()
    }

    fn small() -> Limits {
        Limits {
            fuel: 1_000_000,
            memory: 4 * 65536,
            actions: 100,
            ..Limits::default()
        }
    }

    /// Dwa konta jednej sieci: moduł skompilowany raz, stan każdej instancji osobny.
    #[test]
    fn compiled_module_is_shared_but_state_is_not() {
        // Najmniejszy poprawny moduł (bez wymaganych eksportów) i ten sam z sekcją własną.
        let one = b"\0asm\x01\0\0\0";
        let two = b"\0asm\x01\0\0\0\0\x02\x01x";
        let slots: Vec<Slot> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..4).map(|_| s.spawn(|| compiled(one))).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        assert!(slots.iter().all(|s| Arc::ptr_eq(s, &slots[0])));
        assert!(!Arc::ptr_eq(&compiled(two), &slots[0]));
        // Uszkodzony moduł: błąd za każdym razem.
        let bad = b"\0asm\x01\0\0\0\x7f";
        prepare(bad, Limits::default());
        for _ in 0..2 {
            assert!(matches!(
                Instance::new(bad, Limits::default()),
                Err(PluginError::Load(_))
            ));
        }

        let limits = Limits::default();
        let c = compiled(one);
        let Some(Ok(c)) = c.get() else { panic!() };
        let module = Module::new(&c.engine, ECHO).unwrap();
        let mut a = Instance::from_module(&c.engine, &module, limits).unwrap();
        let mut b = Instance::from_module(&c.engine, &module, limits).unwrap();
        // Pułapka w jednej sesji nie dotyka drugiej.
        assert!(a.deliver(&json!({ "y": 1 })).is_err());
        assert!(a.deliver(&json!({ "a": 1 })).is_err());
        assert_eq!(b.deliver(&json!({ "a": 1 })).unwrap(), [json!({ "a": 1 })]);
    }

    #[test]
    fn echoes_messages() {
        let mut i = echo(small());
        let out = i.deliver(&json!({"api": 1, "a": "ą"})).unwrap();
        assert_eq!(out, vec![json!({"api": 1, "a": "ą"})]);
        // Kolejne wywołanie działa (paliwo odnawiane).
        assert_eq!(i.deliver(&json!({"b": 2})).unwrap().len(), 1);
    }

    #[test]
    fn endless_loop_is_stopped() {
        let mut i = echo(small());
        assert_eq!(i.deliver(&json!({"x": 1})), Err(PluginError::Hung));
        assert!(i.deliver(&json!({"b": 1})).is_err(), "instancja porzucona");
    }

    #[test]
    fn traps_and_limits() {
        assert!(matches!(
            echo(small()).deliver(&json!({"y": 1})),
            Err(PluginError::Crashed(_))
        ));
        assert!(matches!(
            echo(small()).deliver(&json!({"z": 1})),
            Err(PluginError::Crashed(_))
        ));
        let e = echo(small()).deliver(&json!({"w": 1})).unwrap_err();
        assert!(e.to_string().contains("poza pamięcią"), "{e}");
        let e = echo(small()).deliver(&json!({"v": 1})).unwrap_err();
        assert!(e.to_string().contains("zbyt wiele"), "{e}");
        let tiny = Limits {
            action_size: 4,
            ..small()
        };
        let e = echo(tiny).deliver(&json!({"a": 1})).unwrap_err();
        assert!(e.to_string().contains("większa"), "{e}");
    }

    #[test]
    fn bad_modules_are_rejected() {
        let l = Limits::default();
        assert!(matches!(
            Instance::new(b"(module)", l),
            Err(PluginError::Load(_))
        ));
        assert!(matches!(
            Instance::new(b"\0asm\x01\0\0\0", l),
            Err(PluginError::Load(e)) if e.contains("memory")
        ));
        assert!(Instance::new(&[0u8; 10], l).is_err());
        let big = Limits { module: 4, ..l };
        assert!(Instance::new(b"\0asm\x01\0\0\0", big).is_err());
        // Import spoza „hejka.send” (np. WASI) – odmowa.
        let wasi = r#"(module (import "wasi_snapshot_preview1" "fd_write"
            (func (param i32 i32 i32 i32) (result i32))))"#;
        assert!(matches!(load(wasi, l), Err(PluginError::Load(_))));
    }
}
