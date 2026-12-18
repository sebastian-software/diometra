//! The host fills a module-owned UTF-8 input buffer and copies the JSON reply
//! before calling another export. Each panel owns a separate module instance.
use diometra_measurement::Measurement;
use serde_json::{Value, json};
use std::cell::RefCell;

thread_local! {
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve_input(len: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|b| {
        b.resize(len, 0);
        b.as_mut_ptr()
    })
}

fn analyze(bytes: &[u8]) -> Result<Value, String> {
    let v = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    Measurement::decode(v)?.overlays()
}

#[unsafe(no_mangle)]
pub extern "C" fn measure() -> usize {
    BUFFER.with_borrow_mut(|b| {
        let reply = analyze(b).unwrap_or_else(|e| json!({"error":e}));
        *b = reply.to_string().into_bytes();
        b.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn result_ptr() -> *const u8 {
    BUFFER.with_borrow(|b| b.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlays_use_native_rows() {
        let view = analyze(include_bytes!("../../examples/targets.json")).unwrap();
        assert_eq!(view["targets"].as_array().unwrap().len(), 7);
        assert_eq!(view["targets"][0]["intersections"], 1);
        assert!(analyze(b"{}").is_err());
    }
}
