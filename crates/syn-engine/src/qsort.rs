//! The library's `qsort` the data disk's program sorts the things on the
//! screen with (AR 0x3EF24), step for step: things as far down the screen as
//! each other are drawn in whatever order it leaves them, and it does not
//! keep the one they came in.

/// Sorted by `key`, least first.
pub fn qsort<T, K: Fn(&T) -> i32>(items: &mut [T], key: K) {
    let mut waiting: Vec<(usize, usize)> = Vec::new();
    let (mut base, mut n) = (0, items.len());
    loop {
        while n > 1 {
            // (Compared as the original does: by the difference.)
            let over = |items: &[T], a: usize, b: usize| {
                key(&items[a]).wrapping_sub(key(&items[b])).signum()
            };
            if n == 2 {
                if over(items, base, base + 1) > 0 {
                    items.swap(base, base + 1);
                }
                break;
            }
            // The middle one goes first and the others are held against it:
            // `below` of them, not greater, are brought to the front, the
            // last of those that was less being number `less`.
            items.swap(base, base + n / 2);
            let (mut below, mut less) = (0, 0);
            for i in 1..n {
                let c = over(items, base + i, base);
                if c > 0 {
                    continue;
                }
                below += 1;
                if below != i {
                    items.swap(base + i, base + below);
                }
                if c != 0 {
                    less = below;
                }
            }
            if below == n - 1 && less == 0 {
                break;
            }
            if below != 0 {
                items.swap(base, base + below);
            }
            let after = base + below + 1;
            let mut front = below;
            let back = n - below - 1;
            if below != less {
                front = less + 1;
            }
            // The larger part waits.
            if front < back {
                waiting.push((after, back));
                n = front;
            } else {
                waiting.push((base, front));
                (base, n) = (after, back);
            }
        }
        match waiting.pop() {
            Some(next) => (base, n) = next,
            None => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::qsort;

    #[test]
    fn it_sorts() {
        let mut state = 7u32;
        for n in 0..60 {
            let mut v: Vec<i32> = (0..n)
                .map(|_| {
                    state = state.wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
                    (state >> 16) as i32 % 20
                })
                .collect();
            let mut want = v.clone();
            want.sort();
            qsort(&mut v, |&x| x);
            assert_eq!(v, want);
        }
    }

    /// By hand. Three alike, a b c: b goes first (b a c), nothing is less,
    /// and they are left so. Four, 2a 1b 2c 1d: 2c goes first (2c 1b 2a 1d),
    /// the three are not greater, the last less is the third: 1d changes
    /// with 2c (1d 1b 2a 2c); as many were less as not greater, so the first
    /// three are gone through: 1b goes first (1b 1d 2a), 1d not greater and
    /// not less, swapped with it (1d 1b 2a), the front part being the one
    /// up to the last less, and one more.
    #[test]
    fn equals_change_places() {
        let sorted = |v: &[(i32, char)]| {
            let mut v = v.to_vec();
            qsort(&mut v, |x| x.0);
            v.iter().map(|x| x.1).collect::<String>()
        };
        assert_eq!(sorted(&[(1, 'a'), (1, 'b'), (1, 'c')]), "bac");
        assert_eq!(sorted(&[(2, 'a'), (1, 'b'), (2, 'c'), (1, 'd')]), "dbac");
    }
}
