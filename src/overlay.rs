#[cfg(windows)]
mod platform {
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
    pub struct Outline { bars: [HWND; 4] }
    impl Default for Outline {
        fn default() -> Self { Self { bars: [std::ptr::null_mut(); 4] } }
    }
    impl Outline {
        pub fn hide(&mut self) {
            unsafe { for h in self.bars { if !h.is_null() { ShowWindow(h, SW_HIDE); } } }
        }
        pub fn update(&mut self, target: Option<isize>) {
            unsafe {
                let Some(target) = target else { self.hide(); return; };
                let h = target as HWND;
                let mut r: RECT = std::mem::zeroed();
                if IsWindow(h)==0 || IsIconic(h)!=0 || GetForegroundWindow()!=h || GetWindowRect(h,&mut r)==0 { self.hide(); return; }
                let w=r.right-r.left; let t=r.bottom-r.top;
                if w<8 || t<8 { self.hide(); return; }
                let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
                let positions=[(r.left,r.top,w,3),(r.left,r.bottom-3,w,3),(r.left,r.top,3,t),(r.right-3,r.top,3,t)];
                for (i,(x,y,w,t)) in positions.into_iter().enumerate() {
                    if self.bars[i].is_null() {
                        self.bars[i]=CreateWindowExW(WS_EX_LAYERED|WS_EX_TRANSPARENT|WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW, class.as_ptr(), std::ptr::null(), WS_POPUP, x,y,w,t,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());
                        if self.bars[i].is_null() { continue; }
                        SetLayeredWindowAttributes(self.bars[i],0,255,LWA_ALPHA);
                    }
                    let bar=self.bars[i];
                    SetWindowPos(bar, HWND_TOPMOST,x,y,w,t,SWP_NOACTIVATE|SWP_SHOWWINDOW);
                    let dc=GetDC(bar);
                    if !dc.is_null() {
                        let brush=CreateSolidBrush(0x000000ff);
                        if !brush.is_null() {
                            let rect=RECT{left:0,top:0,right:w,bottom:t};
                            FillRect(dc,&rect,brush);
                            DeleteObject(brush);
                        }
                        ReleaseDC(bar,dc);
                    }
                }
            }
        }
    }
    impl Drop for Outline { fn drop(&mut self) { unsafe { for h in self.bars { if !h.is_null() { DestroyWindow(h); } } } } }
}
#[cfg(not(windows))]
mod platform {
    #[derive(Default)] pub struct Outline;
    impl Outline { pub fn update(&mut self, _: Option<isize>) {} }
}
pub use platform::Outline;
