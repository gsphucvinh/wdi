//! Xoá bí mật (mật khẩu Wi-Fi, PIN) khỏi bộ nhớ sau khi đã đưa cho Windows.

/// Ghi đè 0 nội dung `s` (độ dài giữ nguyên) rồi để trình biên dịch không bỏ lượt ghi.
pub fn wipe(s: &mut String) {
    // SAFETY: toàn 0 là UTF-8 hợp lệ.
    unsafe { s.as_bytes_mut().fill(0) };
    std::hint::black_box(s);
}

pub fn wipe_u16(v: &mut [u16]) {
    v.fill(0);
    std::hint::black_box(v);
}

/// Chuỗi UTF-16 kết thúc 0, cấp một lần đủ chỗ (không cấp lại giữa chừng nên không để bản sao rải rác).
pub fn wide(s: &str) -> Vec<u16> {
    let mut v = Vec::with_capacity(s.len() + 1);
    v.extend(s.encode_utf16());
    v.push(0);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipe_and_wide() {
        let mut x = String::from("secret");
        wipe(&mut x);
        assert!(x.bytes().all(|b| b == 0));
        let w = wide("Nhà");
        assert_eq!(w, vec![0x4E, 0x68, 0xE0, 0]);
        assert!(w.capacity() >= "Nhà".len() + 1);
        let mut u = vec![1u16, 2];
        wipe_u16(&mut u);
        assert_eq!(u, vec![0, 0]);
    }
}
