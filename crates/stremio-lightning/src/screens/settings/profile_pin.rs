//! Pure Rust 4-digit PIN validation, salted iterated SHA-256 hashing, and lock timeout logic.

use crate::plumbing::profile_store::ProfilesSettings;
use crate::screens::settings::profiles::ensure_account;
use crate::screens::SelectMenu;

const HASH_ITERATIONS: u32 = 10_000;
const HASH_PREFIX: &str = "v1:";

pub const LOCK_TIMEOUT_OPTIONS: &[(Option<u64>, &str)] = &[
    (Some(0), "On restart"),
    (Some(300_000), "5 minutes"),
    (Some(600_000), "10 minutes"),
    (Some(900_000), "15 minutes"),
    (Some(1_800_000), "30 minutes"),
    (Some(3_600_000), "1 hour"),
    (Some(86_400_000), "24 hours"),
    (None, "Never"),
];

pub fn is_valid_pin(pin: &str) -> bool {
    pin.len() == 4 && pin.bytes().all(|b| b.is_ascii_digit())
}

pub fn hash_pin_with_salt(pin: &str, salt: [u8; 16]) -> Result<String, &'static str> {
    if !is_valid_pin(pin) {
        return Err("PIN must be a 4-digit code");
    }
    let digest = stretch_pin(pin.as_bytes(), &salt);
    Ok(format!(
        "{HASH_PREFIX}{}:{}",
        encode_hex(&salt),
        encode_hex(&digest)
    ))
}

pub fn verify_pin(pin: &str, stored_hash: &str) -> bool {
    if !is_valid_pin(pin) {
        return false;
    }
    let Some(rest) = stored_hash.strip_prefix(HASH_PREFIX) else {
        return false;
    };
    let Some((salt_hex, digest_hex)) = rest.split_once(':') else {
        return false;
    };
    let (Some(salt), Some(expected)) = (decode_hex::<16>(salt_hex), decode_hex::<32>(digest_hex))
    else {
        return false;
    };
    let actual = stretch_pin(pin.as_bytes(), &salt);
    constant_time_eq(&actual, &expected)
}

pub fn set_profile_pin(
    settings: &mut ProfilesSettings,
    account: &str,
    default_name: &str,
    id: &str,
    pin: &str,
    confirm_pin: &str,
    salt: [u8; 16],
) -> Result<(), &'static str> {
    if !is_valid_pin(pin) || !is_valid_pin(confirm_pin) {
        return Err("PIN must be a 4-digit code");
    }
    if pin != confirm_pin {
        return Err("PINs do not match");
    }
    let hashed = hash_pin_with_salt(pin, salt)?;
    let acct = ensure_account(settings, account, default_name);
    let profile = acct
        .profiles
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("Profile not found")?;
    profile.pin_hash = Some(hashed);
    Ok(())
}

pub fn remove_profile_pin(
    settings: &mut ProfilesSettings,
    account: &str,
    default_name: &str,
    id: &str,
) -> Result<(), &'static str> {
    let acct = ensure_account(settings, account, default_name);
    let profile = acct
        .profiles
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("Profile not found")?;
    profile.pin_hash = None;
    Ok(())
}

pub fn set_lock_timeout(
    settings: &mut ProfilesSettings,
    account: &str,
    default_name: &str,
    timeout_ms: Option<u64>,
) {
    let acct = ensure_account(settings, account, default_name);
    acct.pin_lock_timeout_ms = timeout_ms;
}

pub fn lock_timeout_menu(current: Option<u64>) -> SelectMenu {
    let selected = LOCK_TIMEOUT_OPTIONS
        .iter()
        .position(|(ms, _)| *ms == current)
        .unwrap_or(0);
    let title = LOCK_TIMEOUT_OPTIONS[selected].1.to_owned();
    let options = LOCK_TIMEOUT_OPTIONS
        .iter()
        .enumerate()
        .map(|(i, (_, label))| ((*label).to_owned(), i == selected))
        .collect();
    SelectMenu {
        title,
        selected,
        options,
    }
}

pub fn lock_timeout_at(index: usize) -> Option<Option<u64>> {
    LOCK_TIMEOUT_OPTIONS.get(index).map(|(ms, _)| *ms)
}

pub fn set_ask_pin_on_startup(
    settings: &mut ProfilesSettings,
    account_key: &str,
    default_primary_name: &str,
    enabled: bool,
) {
    let acct = ensure_account(settings, account_key, default_primary_name);
    acct.ask_pin_on_startup = enabled;
}

pub fn requires_startup_pin(ask_on_startup: bool, active_has_pin: bool) -> bool {
    ask_on_startup && active_has_pin
}

pub fn requires_pin_unlock(
    has_pin: bool,
    timeout_ms: Option<u64>,
    unlocked_elapsed_ms: Option<u128>,
) -> bool {
    if !has_pin {
        return false;
    }
    let Some(elapsed) = unlocked_elapsed_ms else {
        return true;
    };
    match timeout_ms {
        None | Some(0) => false,
        Some(limit) => elapsed >= limit as u128,
    }
}

fn stretch_pin(pin: &[u8], salt: &[u8; 16]) -> [u8; 32] {
    let mut state = [0u8; 32];
    let mut buf = [0u8; 52];
    for _ in 0..HASH_ITERATIONS {
        buf[..16].copy_from_slice(salt);
        buf[16..48].copy_from_slice(&state);
        buf[48..52].copy_from_slice(pin);
        state = sha256(&buf);
    }
    state
}

fn constant_time_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn decode_hex<const N: usize>(hex: &str) -> Option<[u8; N]> {
    if hex.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    let bytes = hex.as_bytes();
    for i in 0..N {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// FIPS 180-4 SHA-256 (self-contained so no extra crypto crate is added to the workspace).
pub(crate) fn sha256(msg: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (msg.len() as u64) * 8;
    let mut padded = Vec::with_capacity((msg.len() + 9 + 63) & !63);
    padded.extend_from_slice(msg);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}
