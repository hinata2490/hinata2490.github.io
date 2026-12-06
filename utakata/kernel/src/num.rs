//! Integer and fixed-point helpers. The kernel does not use floating point for
//! simulation state: quantities are integers in explicit units and fractions
//! are expressed in permille (1/1000).

/// A fraction in 1/1000 units (`1000` = 100%).
pub type Permille = i32;

/// `value * permille / 1000`, rounded toward zero, computed in 64 bits.
#[inline]
pub fn scale(value: i32, permille: Permille) -> i32 {
    ((value as i64 * permille as i64) / 1000) as i32
}

/// `value * num / den` in 64 bits. Returns 0 when `den == 0`.
#[inline]
pub fn mul_div(value: i64, num: i64, den: i64) -> i64 {
    if den == 0 {
        0
    } else {
        value * num / den
    }
}

/// `part / whole` in permille, 0 when `whole <= 0`.
#[inline]
pub fn permille_of(part: i64, whole: i64) -> Permille {
    if whole <= 0 {
        0
    } else {
        (part * 1000 / whole) as Permille
    }
}

/// Move `current` toward `target` by `rate` permille of the gap (at least one
/// unit while they differ, so values always converge).
#[inline]
pub fn approach(current: i32, target: i32, rate: Permille) -> i32 {
    if current == target {
        return current;
    }
    let step = scale(target - current, rate);
    if step == 0 {
        current + (target - current).signum()
    } else {
        current + step
    }
}

/// Integer square root (floor).
pub fn isqrt(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling() {
        assert_eq!(scale(200, 250), 50);
        assert_eq!(scale(-200, 250), -50);
        assert_eq!(scale(i32::MAX, 1000), i32::MAX);
        assert_eq!(mul_div(10, 3, 0), 0);
        assert_eq!(permille_of(1, 4), 250);
        assert_eq!(permille_of(1, 0), 0);
    }

    #[test]
    fn approach_converges() {
        let mut v = 0;
        for _ in 0..200 {
            v = approach(v, 100, 100);
        }
        assert_eq!(v, 100);
        let mut w = 100;
        for _ in 0..200 {
            w = approach(w, -7, 50);
        }
        assert_eq!(w, -7);
    }

    #[test]
    fn integer_sqrt() {
        for n in 0..2000u64 {
            let r = isqrt(n);
            assert!(r * r <= n && (r + 1) * (r + 1) > n);
        }
        assert_eq!(isqrt(1 << 40), 1 << 20);
    }
}
