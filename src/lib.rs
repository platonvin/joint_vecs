#![feature(macro_metavar_expr)]
#![feature(macro_metavar_expr_concat)]

#[macro_export]
macro_rules! joint_vecs {
    (
        $vis:vis struct $name:ident {
            $( $field:ident : $type:ty ),* $(,)?
        }
    ) => {
        // Main struct for shared allocation, independent lengths.
        $vis struct $name {
            ptr: *mut u8,
            cap: usize,
            // We generate a specific length field for every vector
            $( ${concat(len_, $field)}: usize ),*
        }

        impl $name {
            pub const N: usize = ${count($type)};

            pub fn new() -> Self {
                Self {
                    ptr: std::ptr::null_mut(),
                    cap: 0,
                    // Initialize all lengths to 0
                    $( ${concat(len_, $field)}: 0 ),*
                }
            }

            pub fn with_capacity(cap: usize) -> Self {
                let mut s = Self::new();
                s.reallocate_to(cap);
                s
            }

            pub fn capacity(&self) -> usize {
                self.cap
            }

            // --- Internal Layout Logic (Same as sibling_vecs) ---

            const fn type_infos() -> [(usize, usize); Self::N] {
                [ $( (std::mem::size_of::<$type>(), std::mem::align_of::<$type>()) ),* ]
            }

            fn offsets(cap: usize) -> [usize; Self::N] {
                let infos = Self::type_infos();
                let mut out = [0; Self::N];
                let mut current_offset = 0;

                let mut i = 0;
                while i < Self::N {
                    let (size, align) = infos[i];

                    if align > 0 {
                        let remainder = current_offset % align;
                        if remainder != 0 {
                            current_offset += align - remainder;
                        }
                    }

                    out[i] = current_offset;
                    current_offset += cap * size;
                    i += 1;
                }
                out
            }

            fn layout(cap: usize) -> std::alloc::Layout {
                if cap == 0 {
                    return std::alloc::Layout::new::<u8>();
                }

                let infos = Self::type_infos();
                let offsets = Self::offsets(cap);

                let last_idx = Self::N - 1;
                let (last_size, _) = infos[last_idx];
                let total_size = offsets[last_idx] + (cap * last_size);

                let mut max_align = 1;
                let mut i = 0;
                while i < Self::N {
                    let (_, align) = infos[i];
                    if align > max_align { max_align = align; }
                    i += 1;
                }

                std::alloc::Layout::from_size_align(total_size, max_align).unwrap()
            }

            // --- Allocation Logic ---

            fn reallocate_to(&mut self, new_cap: usize) {
                let old_cap = self.cap;
                if new_cap == old_cap { return; }

                if new_cap == 0 {
                    if old_cap > 0 {
                        unsafe {
                            std::alloc::dealloc(self.ptr, Self::layout(old_cap));
                        }
                    }
                    self.ptr = std::ptr::null_mut();
                    self.cap = 0;
                    // Reset all lengths to 0 on full dealloc
                    $( self.${concat(len_, $field)} = 0; )*
                    return;
                }

                let old_layout = Self::layout(old_cap);
                let new_layout = Self::layout(new_cap);

                unsafe {
                    let new_ptr = if old_cap == 0 {
                        std::alloc::alloc(new_layout)
                    } else {
                        std::alloc::realloc(self.ptr, old_layout, new_layout.size())
                    };

                    if new_ptr.is_null() { std::alloc::handle_alloc_error(new_layout); }

                    self.ptr = new_ptr;
                    self.cap = new_cap;

                    if old_cap > 0 {
                        let old_offsets = Self::offsets(old_cap);
                        let new_offsets = Self::offsets(new_cap);
                        let infos = Self::type_infos();

                        // Collect current lengths into an array for the loop
                        let current_lens = [ $( self.${concat(len_, $field)} ),* ];

                        // Shift data. Reverse order prevents overwriting if growing in-place.
                        for i in (1..Self::N).rev() {
                            let (size, _) = infos[i];
                            // joint_vecs specific: only copy valid items for this field
                            let size_bytes = current_lens[i] * size;

                            let src = self.ptr.add(old_offsets[i]);
                            let dst = self.ptr.add(new_offsets[i]);

                            std::ptr::copy(src, dst, size_bytes);
                        }
                    }
                }
            }

            fn grow(&mut self) {
                let new_cap = if self.cap == 0 { 4 } else { self.cap * 2 };
                self.reallocate_to(new_cap);
            }

            pub fn clear(&mut self) {
                let offsets = Self::offsets(self.cap);
                unsafe {
                    $(
                        if self.${concat(len_, $field)} > 0 {
                            if std::mem::needs_drop::<$type>() {
                                let offset = offsets[${index()}];
                                let base = self.ptr.add(offset) as *mut $type;
                                for i in 0..self.${concat(len_, $field)} {
                                    std::ptr::drop_in_place(base.add(i));
                                }
                            }
                            self.${concat(len_, $field)} = 0;
                        }
                    )*
                }
            }

            pub fn as_slices(&self) -> ( $( &[$type], )* ) {
                ( $( self.$field(), )* )
            }

            pub fn as_mut_slices(&mut self) -> ( $( &mut [$type], )* ) {
                // yeah we famously cant borrow like this. So just inline and duplicate code.
                ( $(
                    {
                        let offsets = Self::offsets(self.cap);
                        unsafe {
                            std::slice::from_raw_parts_mut(
                                self.ptr.add(offsets[${index()}]) as *mut $type,
                                self.${concat(len_, $field)}
                            )
                        }
                    }
                , )* )
            }

            // Convenience: push all at once if they happen to be sync'd
            pub fn push(&mut self, $( $field: $type ),* ) {
                $( self.${concat(push_, $field)}($field); )*
            }

            $(
                // Getter for slice
                #[allow(nonstandard_style)]
                pub fn $field(&self) -> &[$type] {
                     let offsets = Self::offsets(self.cap);
                     unsafe {
                         std::slice::from_raw_parts(
                             self.ptr.add(offsets[${index()}]) as *const $type,
                             self.${concat(len_, $field)}
                         )
                     }
                }

                // Mutable slice
                #[allow(nonstandard_style)]
                pub fn ${concat($field, _mut)}(&mut self) -> &mut [$type] {
                    let offsets = Self::offsets(self.cap);
                    unsafe {
                        std::slice::from_raw_parts_mut(
                            self.ptr.add(offsets[${index()}]) as *mut $type,
                            self.${concat(len_, $field)}
                        )
                    }
                }

                // Push specific to this field
                #[allow(nonstandard_style)]
                pub fn ${concat(push_, $field)}(&mut self, val: $type) {
                    if self.${concat(len_, $field)} == self.cap {
                        self.grow();
                    }

                    let offsets = Self::offsets(self.cap);
                    unsafe {
                        // ${index()} maps correctly to the outer loop iteration for this specific field
                        let offset = offsets[${index()}];
                        let base = self.ptr.add(offset) as *mut $type;
                        base.add(self.${concat(len_, $field)}).write(val);
                    }
                    self.${concat(len_, $field)} += 1;
                }

                // Swap remove specific to this field
                #[allow(nonstandard_style)]
                pub fn ${concat(swap_remove_, $field)}(&mut self, index: usize) -> $type {
                    let len = self.${concat(len_, $field)};
                    debug_assert!(index < len);

                    let offsets = Self::offsets(self.cap);
                    unsafe {
                        let offset = offsets[${index()}];
                        let base = self.ptr.add(offset) as *mut $type;
                        let dst = base.add(index);
                        let val = std::ptr::read(dst);

                        let last_idx = len - 1;
                        if index != last_idx {
                            let src = base.add(last_idx);
                            std::ptr::copy_nonoverlapping(src, dst, 1);
                        }
                        self.${concat(len_, $field)} -= 1;
                        val
                    }
                }

                // Length getter specific to this field
                #[allow(nonstandard_style)]
                pub fn ${concat(len_, $field)}(&self) -> usize {
                    self.${concat(len_, $field)}
                }
            )*
        }

        impl Drop for $name {
            fn drop(&mut self) {
                // Drop only valid items for each distinct length
                if self.cap > 0 {
                    let offsets = Self::offsets(self.cap);
                    unsafe {
                        $(
                            if std::mem::needs_drop::<$type>() {
                                let offset = offsets[${index()}];
                                let base = self.ptr.add(offset) as *mut $type;
                                for i in 0..self.${concat(len_, $field)} {
                                    std::ptr::drop_in_place(base.add(i));
                                }
                            }
                        )*
                        std::alloc::dealloc(self.ptr, Self::layout(self.cap));
                    }
                }
            }
        }
    };
}
