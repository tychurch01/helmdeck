//! Phone pairing: a 6-digit code shown on the PC is swapped for a long random token.
//!
//! The code is single-use and is replaced after `MAX_MISSES` wrong guesses from any
//! socket, so guessing it means starting over every few tries.
use rand::Rng;

/// Wrong codes (from all phones together) before the code is replaced.
pub const MAX_MISSES: u32 = 10;

pub struct Pairing {
    code: String,
    tokens: Vec<String>,
    misses: u32,
    on_new_code: Box<dyn Fn(&str) + Send>,
}

fn new_code() -> String {
    format!("{:06}", rand::rng().random_range(0..1_000_000u32))
}

impl Pairing {
    pub fn new(tokens: Vec<String>) -> Pairing {
        Pairing { code: new_code(), tokens, misses: 0, on_new_code: Box::new(|_| {}) }
    }

    /// Called with each replacement code, so the PC window can show it.
    pub fn set_on_new_code(&mut self, f: impl Fn(&str) + Send + 'static) {
        self.on_new_code = Box::new(f);
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    fn rotate(&mut self) {
        let old = std::mem::take(&mut self.code);
        self.code = loop {
            let c = new_code();
            if c != old {
                break c;
            }
        };
        self.misses = 0;
        (self.on_new_code)(&self.code);
    }

    /// Returns a new token if `code` matches. Either way the code may be replaced.
    pub fn pair(&mut self, code: &str) -> Option<String> {
        if code.trim() != self.code {
            self.misses += 1;
            if self.misses >= MAX_MISSES {
                self.rotate();
            }
            return None;
        }
        let bytes: [u8; 32] = rand::rng().random();
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.tokens.push(token.clone());
        self.rotate();
        Some(token)
    }

    pub fn check(&self, token: &str) -> bool {
        !token.is_empty() && self.tokens.iter().any(|t| t == token)
    }

    pub fn tokens(&self) -> Vec<String> {
        self.tokens.clone()
    }
}
