//! Keys of a manual order: plain base-62 texts (`0-9A-Za-z`) whose order is their ASCII
//! order, so a list keeps the place a user gave an item when only that item's key changes.
//! A key never ends in `0`, so there is always a key between two others.

// shortcut: keys are never rebalanced; repeated inserts at one place make them longer by
// about one digit per 5 inserts; rebalance when a key passes ~32 chars.

const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

fn digit(c: u8) -> usize {
    DIGITS.iter().position(|&d| d == c).unwrap_or(0)
}

/// Whether `key` is a key of this module: not empty, base-62 digits only, not ending in
/// `0` (a key read from a file may be anything).
pub fn valid(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|c| DIGITS.contains(&c)) && !key.ends_with('0')
}

/// A key between `a` and `b` (`a < b`); an empty `a` is the start, an empty `b` the end.
pub fn between(a: &str, b: &str) -> String {
    debug_assert!(b.is_empty() || a < b, "{a:?} is not before {b:?}");
    let mut out = String::new();
    let (mut a, mut b) = (a.as_bytes(), (!b.is_empty()).then_some(b.as_bytes()));
    loop {
        if let Some(bb) = b {
            // The common prefix, with `a` padded by zeros.
            let n = (0..bb.len()).take_while(|&i| a.get(i).copied().unwrap_or(b'0') == bb[i]).count();
            out.extend(bb[..n].iter().map(|&c| c as char));
            a = a.get(n..).unwrap_or_default();
            b = Some(&bb[n..]).filter(|r| !r.is_empty());
        }
        let da = a.first().map_or(0, |&c| digit(c));
        let db = b.and_then(|b| b.first()).map_or(DIGITS.len(), |&c| digit(c));
        if db > da + 1 {
            out.push(DIGITS[(da + db).div_ceil(2)] as char);
            return out;
        }
        match b {
            Some(bb) if bb.len() > 1 => {
                out.push(bb[0] as char);
                return out;
            }
            _ => {
                out.push(DIGITS[da] as char);
                a = a.get(1..).unwrap_or_default();
                b = None;
            }
        }
    }
}

/// `n` keys in order, spread evenly over keys of one width (trailing `0`s left out).
pub fn spread(n: usize) -> Vec<String> {
    let base = DIGITS.len() as u128;
    let (mut width, mut room) = (1, base);
    while room < 2 * (n as u128 + 1) {
        width += 1;
        room *= base;
    }
    (1..=n as u128)
        .map(|i| {
            let mut v = i * room / (n as u128 + 1);
            let mut key = vec![b'0'; width];
            for k in key.iter_mut().rev() {
                *k = DIGITS[(v % base) as usize];
                v /= base;
            }
            let key = String::from_utf8(key).unwrap_or_default();
            key.trim_end_matches('0').to_string()
        })
        .collect()
}

/// Gives `keys[me]` a key that puts it before `keys[before]` (None: at the end), changing
/// no other key where it can. `keys` are the keys of one list in its shown order: those
/// with a key first, ordered. Items added since the last move (no key) get keys after the
/// last one; a list with a foreign or unordered key, or none, is keyed anew in its order.
pub fn place(keys: &mut [String], me: usize, before: Option<usize>) {
    if before == Some(me) || me >= keys.len() {
        return;
    }
    let n = keys.iter().take_while(|k| !k.is_empty()).count();
    let kept = n > 0 && keys[..n].iter().all(|k| valid(k)) && keys[..n].windows(2).all(|w| w[0] < w[1]) && keys[n..].iter().all(String::is_empty);
    if kept {
        let mut last = keys[n - 1].clone();
        for k in &mut keys[n..] {
            last = between(&last, "");
            *k = last.clone();
        }
    } else {
        let n = keys.len();
        for (k, new) in keys.iter_mut().zip(spread(n)) {
            *k = new;
        }
    }
    let others: Vec<usize> = (0..keys.len()).filter(|&i| i != me).collect();
    let at = before.and_then(|b| others.iter().position(|&i| i == b)).unwrap_or(others.len());
    let key_at = |p: Option<usize>| p.and_then(|p| others.get(p)).map_or(String::new(), |&i| keys[i].clone());
    keys[me] = between(&key_at(at.checked_sub(1)), &key_at(Some(at)));
}

#[cfg(test)]
mod tests;
