//! AES-128 decryption in CBC mode, hand-written (no dependency, as the XACT reader and the JSON store are). Only what the `.plr`
//! reader needs: `Player.ENCRYPTION_KEY` is `UnicodeEncoding("h3y_gUyZ")`, 16 bytes, used as both the key and the IV of a
//! `RijndaelManaged` (128-bit block, CBC; the load reads with no padding, so the trailing padding block is the reader's to ignore).

fn xtime(a: u8) -> u8 {
    (a << 1) ^ if a & 0x80 != 0 { 0x1B } else { 0 }
}

fn gmul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0;
    while b != 0 {
        if b & 1 != 0 {
            p ^= a;
        }
        a = xtime(a);
        b >>= 1;
    }
    p
}

/// The S-box, generated from the field inverse and the affine map (FIPS 197 5.1.1).
fn sbox() -> [u8; 256] {
    let mut s = [0u8; 256];
    let (mut p, mut q) = (1u8, 1u8);
    loop {
        p = p ^ (p << 1) ^ if p & 0x80 != 0 { 0x1B } else { 0 };
        q ^= q << 1;
        q ^= q << 2;
        q ^= q << 4;
        if q & 0x80 != 0 {
            q ^= 0x09;
        }
        let x = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4);
        s[p as usize] = x ^ 0x63;
        if p == 1 {
            break;
        }
    }
    s[0] = 0x63;
    s
}

/// The expanded key of a 16-byte key: 11 round keys.
fn expand(key: &[u8; 16], sb: &[u8; 256]) -> [[u8; 16]; 11] {
    let mut w = [[0u8; 4]; 44];
    for i in 0..4 {
        w[i].copy_from_slice(&key[4 * i..4 * i + 4]);
    }
    let mut rcon = 1u8;
    for i in 4..44 {
        let mut t = w[i - 1];
        if i % 4 == 0 {
            t = [sb[t[1] as usize] ^ rcon, sb[t[2] as usize], sb[t[3] as usize], sb[t[0] as usize]];
            rcon = xtime(rcon);
        }
        for k in 0..4 {
            w[i][k] = w[i - 4][k] ^ t[k];
        }
    }
    let mut rk = [[0u8; 16]; 11];
    for r in 0..11 {
        for c in 0..4 {
            rk[r][4 * c..4 * c + 4].copy_from_slice(&w[4 * r + c]);
        }
    }
    rk
}

fn add_round_key(s: &mut [u8; 16], k: &[u8; 16]) {
    for i in 0..16 {
        s[i] ^= k[i];
    }
}

fn inv_shift_rows(s: &mut [u8; 16]) {
    // State is column-major: s[4 * col + row]. Row r rotates right by r.
    let t = *s;
    for r in 1..4 {
        for c in 0..4 {
            s[4 * ((c + r) % 4) + r] = t[4 * c + r];
        }
    }
}

fn inv_mix_columns(s: &mut [u8; 16]) {
    for c in 0..4 {
        let a = [s[4 * c], s[4 * c + 1], s[4 * c + 2], s[4 * c + 3]];
        s[4 * c] = gmul(a[0], 14) ^ gmul(a[1], 11) ^ gmul(a[2], 13) ^ gmul(a[3], 9);
        s[4 * c + 1] = gmul(a[0], 9) ^ gmul(a[1], 14) ^ gmul(a[2], 11) ^ gmul(a[3], 13);
        s[4 * c + 2] = gmul(a[0], 13) ^ gmul(a[1], 9) ^ gmul(a[2], 14) ^ gmul(a[3], 11);
        s[4 * c + 3] = gmul(a[0], 11) ^ gmul(a[1], 13) ^ gmul(a[2], 9) ^ gmul(a[3], 14);
    }
}

/// Decrypts `data` (a multiple of 16 bytes; a trailing partial block is dropped) with AES-128 in CBC mode.
pub fn decrypt_cbc(data: &[u8], key: &[u8; 16], iv: &[u8; 16]) -> Vec<u8> {
    let sb = sbox();
    let mut inv = [0u8; 256];
    for (i, v) in sb.iter().enumerate() {
        inv[*v as usize] = i as u8;
    }
    let rk = expand(key, &sb);
    let mut out = Vec::with_capacity(data.len());
    let mut prev = *iv;
    for block in data.chunks_exact(16) {
        let mut s = [0u8; 16];
        s.copy_from_slice(block);
        add_round_key(&mut s, &rk[10]);
        for round in (0..10).rev() {
            inv_shift_rows(&mut s);
            for b in s.iter_mut() {
                *b = inv[*b as usize];
            }
            add_round_key(&mut s, &rk[round]);
            if round != 0 {
                inv_mix_columns(&mut s);
            }
        }
        for i in 0..16 {
            s[i] ^= prev[i];
        }
        prev.copy_from_slice(block);
        out.extend_from_slice(&s);
    }
    out
}

/// Encrypts `data` with AES-128 in CBC mode. PKCS7 padding, `RijndaelManaged`'s default: always at least one byte, the count in every one.
pub fn encrypt_cbc(data: &[u8], key: &[u8; 16], iv: &[u8; 16]) -> Vec<u8> {
    let sb = sbox();
    let rk = expand(key, &sb);
    let pad = 16 - data.len() % 16;
    let mut out = data.to_vec();
    out.resize(data.len() + pad, pad as u8);
    let mut prev = *iv;
    for block in out.chunks_exact_mut(16) {
        let mut s: [u8; 16] = core::array::from_fn(|i| block[i] ^ prev[i]);
        add_round_key(&mut s, &rk[0]);
        for (round, k) in rk.iter().enumerate().skip(1) {
            // SubBytes and ShiftRows (row r rotates left by r), then MixColumns but for the last round.
            let t: [u8; 16] = core::array::from_fn(|i| sb[s[(i + 4 * (i % 4)) % 16] as usize]);
            s = if round == 10 { t } else { core::array::from_fn(|i| { let (c, r) = (i / 4 * 4, i % 4); gmul(t[i], 2) ^ gmul(t[c + (r + 1) % 4], 3) ^ t[c + (r + 2) % 4] ^ t[c + (r + 3) % 4] }) };
            add_round_key(&mut s, k);
        }
        block.copy_from_slice(&s);
        prev = s;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The FIPS 197 block and the SP 800-38A chain the other way, each with its padding block; and every length comes back.
    #[test]
    fn encryption_undoes_decryption() {
        let key: [u8; 16] = core::array::from_fn(|i| i as u8);
        let pt: Vec<u8> = (0..16).map(|i| (i * 0x11) as u8).collect();
        assert_eq!(encrypt_cbc(&pt, &key, &[0; 16])[..16], [0x69, 0xc4, 0xe0, 0xd8, 0x6a, 0x7b, 0x04, 0x30, 0xd8, 0xcd, 0xb7, 0x80, 0x70, 0xb4, 0xc5, 0x5a]);
        for n in 0..50usize {
            let d: Vec<u8> = (0..n).map(|i| (i * 7) as u8).collect();
            let back = decrypt_cbc(&encrypt_cbc(&d, &key, &key), &key, &key);
            assert!(back[..n] == d[..] && back.len() == n / 16 * 16 + 16 && back[n..].iter().all(|b| *b as usize == back.len() - n));
        }
    }

    #[test]
    fn the_sbox_is_the_standard_one() {
        let s = sbox();
        assert_eq!((s[0], s[1], s[0x53], s[0xFF]), (0x63, 0x7C, 0xED, 0x16));
    }

    /// FIPS 197 appendix C.1: key 000102...0f, plaintext 00112233...ff, ciphertext 69c4e0d8 6a7b0430 d8cdb780 70b4c55a (one block, a zero IV).
    #[test]
    fn the_fips_197_vector_decrypts() {
        let key: [u8; 16] = core::array::from_fn(|i| i as u8);
        let ct = [0x69, 0xc4, 0xe0, 0xd8, 0x6a, 0x7b, 0x04, 0x30, 0xd8, 0xcd, 0xb7, 0x80, 0x70, 0xb4, 0xc5, 0x5a];
        let pt: Vec<u8> = (0..16).map(|i| (i * 0x11) as u8).collect();
        assert_eq!(decrypt_cbc(&ct, &key, &[0; 16]), pt);
    }

    /// CBC chaining: the second block is xored with the first ciphertext block (SP 800-38A F.2.2, AES-128 CBC).
    #[test]
    fn the_sp_800_38a_cbc_vector_decrypts() {
        let key = [0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf, 0x4f, 0x3c];
        let iv: [u8; 16] = core::array::from_fn(|i| i as u8);
        let ct = [
            0x76, 0x49, 0xab, 0xac, 0x81, 0x19, 0xb2, 0x46, 0xce, 0xe9, 0x8e, 0x9b, 0x12, 0xe9, 0x19, 0x7d, 0x50, 0x86, 0xcb, 0x9b, 0x50, 0x72, 0x19, 0xee, 0x95, 0xdb, 0x11, 0x3a, 0x91, 0x76, 0x78, 0xb2,
        ];
        let pt = [
            0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96, 0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93, 0x17, 0x2a, 0xae, 0x2d, 0x8a, 0x57, 0x1e, 0x03, 0xac, 0x9c, 0x9e, 0xb7, 0x6f, 0xac, 0x45, 0xaf, 0x8e, 0x51,
        ];
        assert_eq!(decrypt_cbc(&ct, &key, &iv), pt);
    }
}
