#![feature(macro_metavar_expr)]
#![feature(macro_metavar_expr_concat)]

#[cfg(test)]
mod tests {
    use joint_vecs::*;

    #[test]
    fn compiles_and_new() {
        joint_vecs!(
            pub struct SiblingVecs3 {
                a: i32,
                b: f64,
                c: bool,
            }
        );
        let v = SiblingVecs3::new();
        assert_eq!(v.capacity(), 0);
        assert_eq!(v.len_a(), 0);
    }

    #[test]
    fn push_and_read() {
        joint_vecs!(
            pub struct SiblingVecs3 {
                a: i32,
                b: f64,
                c: bool,
            }
        );

        let mut v = SiblingVecs3::new();
        v.push_a(1);
        v.push_b(2.0);
        v.push_c(true);

        v.push_b(20.0);

        // Individual getters
        assert_eq!(v.a()[0], 1);
        assert_eq!(v.b()[0], 2.0);
        assert_eq!(v.c()[0], true);

        v.push_a(10);
        v.push_c(false);

        assert_eq!(v.a()[1], 10);
        assert_eq!(v.b()[1], 20.0);
        assert_eq!(v.c()[1], false);
    }

    #[test]
    fn mut_slices() {
        joint_vecs!(
            pub struct SiblingVecs3 {
                a: i32,
                b: f64,
                c: bool,
            }
        );

        let mut v = SiblingVecs3::new();
        v.push(5, 3.5, false); // Using the combined push helper
        {
            let (a, b, c) = v.as_mut_slices();
            a[0] = 42;
            b[0] *= 2.0;
            c[0] = true;
        }
        let (a, b, c) = v.as_slices();
        assert_eq!(a[0], 42);
        assert_eq!(b[0], 7.0);
        assert!(c[0]);
    }

    #[test]
    fn resize_triggers_realloc() {
        joint_vecs!(
            pub struct SiblingVecs3 {
                a: i32,
                b: f64,
                c: bool,
            }
        );

        let mut v = SiblingVecs3::with_capacity(2);
        // We push different amounts to test the independent length logic during growth
        for i in 0..10 {
            v.push_a(i as i32);
            if i < 5 {
                v.push_b(i as f64);
            }
            v.push_c(i % 2 == 0);
        }

        let (a, b, c) = v.as_slices();
        assert_eq!(a.len(), 10);
        assert_eq!(b.len(), 5);
        assert_eq!(c.len(), 10);

        assert_eq!(a[9], 9);
        assert_eq!(b[4], 4.0);
        assert!(!c[9]);
    }

    #[test]
    fn drop_works_no_panic() {
        joint_vecs!(
            pub struct SiblingVecs3 {
                a: String, // Use Drop type to verify drop logic
                b: f64,
                c: Vec<u8>, // Use Drop type
            }
        );

        let mut v = SiblingVecs3::new();
        v.push_a("hello".to_string());
        v.push_c(vec![1, 2, 3]);
        // just drop - Miri would catch leaks here
        drop(v);
    }

    #[test]
    fn zero_capacity_edge() {
        joint_vecs!(
            pub struct SiblingVecs2 {
                a: i32,
                b: f64,
            }
        );
        let v = SiblingVecs2::new();
        assert!(v.ptr.is_null());
        assert_eq!(v.capacity(), 0);
        assert_eq!(v.len_a(), 0);
        assert_eq!(v.len_b(), 0);
    }

    #[test]
    fn alignment_and_padding_handled() {
        joint_vecs!(
            pub struct SiblingVecsU {
                a: u8,
                b: u64, // Needs 8-byte alignment
            }
        );
        let mut v = SiblingVecsU::new();
        for i in 0..5 {
            v.push_a(i as u8);
            v.push_b(i as u64 * 1000);
        }
        let (small, big) = v.as_slices();
        assert_eq!(small, &[0, 1, 2, 3, 4]);
        assert_eq!(big, &[0, 1000, 2000, 3000, 4000]);

        // Ensure the pointer for 'b' is actually aligned
        let b_ptr = big.as_ptr() as usize;
        assert_eq!(b_ptr % 8, 0, "u64 array must be 8-byte aligned");
    }

    #[test]
    fn swap_remove_test() {
        joint_vecs!(
            pub struct SiblingVecs2 {
                a: i32,
                b: i32,
            }
        );
        let mut v = SiblingVecs2::new();
        v.push_a(10);
        v.push_a(20);
        v.push_a(30);

        v.push_b(100);

        let removed = v.swap_remove_a(0);
        assert_eq!(removed, 10);
        assert_eq!(v.a(), &[30, 20]); // 30 swapped to index 0
        assert_eq!(v.b(), &[100]); // b remains untouched
    }
}
