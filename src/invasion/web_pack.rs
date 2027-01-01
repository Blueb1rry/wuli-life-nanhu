use macroquad::prelude::next_frame;
use std::sync::OnceLock;

pub(crate) struct Pack {
    id: u32,
    data: OnceLock<Vec<u8>>,
}

pub(crate) static RAID: Pack = Pack {
    id: 0,
    data: OnceLock::new(),
};
pub(crate) static FIELD: Pack = Pack {
    id: 1,
    data: OnceLock::new(),
};

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn nanhu_pack(dst: *mut u8, len: usize, pack: u32) -> usize;
}

impl Pack {
    pub(crate) fn prefetch(&self) {
        if option_env!("NANHU_WEB_PACK").is_some() && self.data.get().is_none() {
            // SAFETY: length zero starts a request without writing to memory.
            unsafe { nanhu_pack(std::ptr::null_mut(), 0, self.id) };
        }
    }

    pub(crate) async fn ready(&self) {
        if option_env!("NANHU_WEB_PACK").is_none() || self.data.get().is_some() {
            return;
        }
        loop {
            // SAFETY: the JS bridge only writes after checking the entire length.
            let len = unsafe { nanhu_pack(std::ptr::null_mut(), 1, self.id) };
            if len != 0 {
                let mut data = vec![0; len];
                if unsafe { nanhu_pack(data.as_mut_ptr(), len, self.id) } == len {
                    let _ = self.data.set(data);
                    return;
                }
            }
            next_frame().await;
        }
    }
}

pub(super) fn asset(index: &str, name: &str) -> &'static [u8] {
    // Offsets come from the compile-time manifest, never from the response.
    let pack = if name.starts_with("field/") {
        &FIELD
    } else {
        &RAID
    };
    let data = pack.data.get().expect("invasion resources loaded");
    let entry = index
        .split(',')
        .find_map(|row| {
            let (file, range) = row.split_once(':')?;
            (file == name).then_some(range)
        })
        .expect("packed asset");
    let (start, len) = entry.split_once(':').unwrap();
    let start = start.parse::<usize>().unwrap();
    &data[start..start + len.parse::<usize>().unwrap()]
}
