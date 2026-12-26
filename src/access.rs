//! Password to open the panel from another device, and the key carried by the overlay links. Only used with
//! --password or --server.

use crate::{config, paths};
use sha2::{Digest, Sha256};
use std::net::{IpAddr, Ipv6Addr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MIN_LENGTH: usize = 8;
/// After this many failures you have to wait, so guessing the password by trial is not feasible.
const MAX_FAILURES: u32 = 10;
/// Different addresses that can be failing at the same time.
const MAX_ADDRESSES: usize = 100;
const LOCKOUT: Duration = Duration::from_secs(60);

pub struct Access {
    key: String,
    /// Random and unique to this installation: the session and the overlay key are derived from it.
    secret: Mutex<String>,
    /// Who, how many, and the latest one.
    failures: Mutex<Vec<(Option<IpAddr>, u32, Instant)>>,
}

impl Access {
    pub fn new(key: String) -> Result<Self, String> {
        if key.chars().count() < MIN_LENGTH {
            return Err(format!("The password must have at least {MIN_LENGTH} characters."));
        }
        let secret = match std::fs::read_to_string(paths::config().join("secret")) {
            Ok(s) if s.len() == 64 => s,
            _ => create_secret()?,
        };
        Ok(Self::with_secret(key, secret))
    }

    /// To open the app again with the same one.
    #[cfg(any(windows, target_os = "linux"))]
    pub fn password(&self) -> &str {
        &self.key
    }

    /// Closes every session and changes the overlay links, in case one was seen on stream.
    pub fn renew(&self) -> Result<(), String> {
        *self.secret.lock().unwrap() = create_secret()?;
        Ok(())
    }

    fn with_secret(key: String, secret: String) -> Self {
        Access { key, secret: secret.into(), failures: Default::default() }
    }

    fn derive_key(&self, purpose: &str) -> String {
        hex(&Sha256::digest(format!("{}\n{purpose}\n{}", self.secret.lock().unwrap(), self.key)))
    }

    /// What the cookie stores. Changing the password closes every session.
    pub fn session(&self) -> String {
        self.derive_key("panel")
    }

    /// Goes in the overlay links. It does not depend on the password, so changing that does not break them.
    pub fn for_overlays(&self) -> String {
        hex(&Sha256::digest(format!("{}\noverlays", self.secret.lock().unwrap())))[..20].into()
    }

    /// The session, if the password is right. Each address has its own attempts, so whoever uses them up cannot
    /// lock the owner out; and all together they cannot try without limit either. A session already open never waits.
    pub fn login(&self, key: &str, from: Option<IpAddr>) -> Result<String, &'static str> {
        let from = from.map(network_of);
        let mut failures = self.failures.lock().unwrap();
        failures.retain(|(_, _, t)| t.elapsed() < LOCKOUT);
        let theirs = failures.iter().position(|(d, ..)| *d == from);
        if theirs.map_or(failures.len() >= MAX_ADDRESSES, |i| failures[i].1 >= MAX_FAILURES) {
            return Err("Too many attempts. Wait a minute.");
        }
        if equal(key, &self.key) {
            theirs.map(|i| failures.swap_remove(i));
            return Ok(self.session());
        }
        match theirs {
            Some(i) => failures[i] = (from, failures[i].1 + 1, Instant::now()),
            None => failures.push((from, 1, Instant::now())),
        }
        Err("Wrong password.")
    }

    pub fn is_session(&self, value: &str) -> bool {
        equal(value, &self.session())
    }

    pub fn is_overlay_key(&self, value: &str) -> bool {
        equal(value, &self.for_overlays())
    }
}

fn create_secret() -> Result<String, String> {
    let mut random = [0u8; 32];
    getrandom::fill(&mut random).map_err(|e| e.to_string())?;
    let secret = hex(&random);
    let path = paths::config().join("secret");
    config::write(&path, secret.as_bytes()).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    Ok(secret)
}

/// With IPv6 a home has millions of addresses, and a rented server up to thousands of networks, but they all start the same.
fn network_of(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => Ipv6Addr::from_bits(v6.to_bits() >> 80 << 80).into(),
        v4 => v4,
    }
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

/// Comparing digests keeps the timing from revealing how much was right.
fn equal(a: &str, b: &str) -> bool {
    Sha256::digest(a) == Sha256::digest(b)
}

#[cfg(test)]
pub fn for_tests() -> Access {
    Access::with_secret("contraseña".into(), "0".repeat(64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_session_and_overlays() {
        let a = for_tests();
        assert!(Access::new("short".into()).is_err());
        let s = a.login("contraseña", None).unwrap();
        assert!(a.is_session(&s) && !a.is_session("") && !a.is_session(&a.for_overlays()));
        assert!(a.is_overlay_key(&a.for_overlays()) && !a.is_overlay_key("") && !a.is_overlay_key(&s));
        // Changing the password closes the sessions but does not break the links.
        let other = Access::with_secret("different".into(), "0".repeat(64));
        assert!(!other.is_session(&s) && other.is_overlay_key(&a.for_overlays()));
    }

    #[test]
    fn slows_down_password_guessing() {
        let a = for_tests();
        let ana = "2001:db8::1".parse().ok();
        for _ in 0..MAX_FAILURES {
            assert_eq!(a.login("bad", ana).unwrap_err(), "Wrong password.");
        }
        for same in ["2001:db8::1", "2001:db8::2:1", "2001:db8:0:9::1"] {
            assert!(a.login("contraseña", same.parse().ok()).unwrap_err().starts_with("Too many"));
        }
        assert!(a.login("contraseña", "203.0.113.9".parse().ok()).is_ok());
        a.failures.lock().unwrap()[0].2 = Instant::now().checked_sub(LOCKOUT * 2).unwrap();
        assert!(a.login("contraseña", ana).is_ok());
    }
}
