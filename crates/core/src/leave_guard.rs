//! Khi nào "chuột rời bảng" được phép đóng bảng (thuần; island giữ timer và hình học).
//!
//! Luật bắt buộc: bảng đổi cỡ (mở tool, đổi chiều cao) làm chuột đang ở trong bỗng lọt ra ngoài thì **không**
//! tự thu. Chỉ thu khi bấm ra ngoài, ESC, hoặc chuột đã vào lại bảng rồi rê ra.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeaveGuard {
    /// Chuột đã ở trong bảng kể từ lúc mở.
    entered: bool,
    /// Bảng đổi cỡ bỏ chuột lại bên ngoài; còn đúng tới khi chuột thật sự vào lại.
    stranded: bool,
}

impl LeaveGuard {
    /// Bảng mở từ lúc đóng. `pointer_inside`: chuột đang ở trên island (mở bằng chuột, không phải phím).
    pub fn opened(&mut self, pointer_inside: bool) {
        *self = LeaveGuard { entered: pointer_inside, stranded: false };
    }

    /// Chuột di chuyển trong hình đích của bảng.
    pub fn pointer_inside(&mut self) {
        self.entered = true;
        self.stranded = false;
    }

    /// Bảng đổi cỡ: chuột nằm trong hình đích cũ (`was_inside`) và hình đích mới (`now_inside`) hay không.
    pub fn resized(&mut self, was_inside: bool, now_inside: bool) {
        if was_inside && !now_inside {
            self.entered = false;
            self.stranded = true;
        }
    }

    pub fn stranded(&self) -> bool {
        self.stranded
    }

    /// Được đếm giờ rời / đóng vì chuột ở ngoài không. `focus`: island đang nhận phím, nên bấm ra ngoài và ESC
    /// đóng được bảng.
    pub fn may_close(&self, focus: bool) -> bool {
        !self.stranded && (self.entered || !focus)
    }
}
