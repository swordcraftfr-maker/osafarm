#[cfg(windows)]
mod platform {
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
    unsafe extern "system" fn paint_proc(bar: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_PAINT {
            let i = GetWindowLongPtrW(bar,GWLP_USERDATA);
            let mut bounds: RECT = std::mem::zeroed();
            GetClientRect(bar,&mut bounds);
            let w=bounds.right; let t=bounds.bottom;
                    let mut ps: PAINTSTRUCT = std::mem::zeroed();
                    let dc=BeginPaint(bar,&mut ps);
                    if !dc.is_null() {
                        let brush=CreateSolidBrush(if i==4 { 0x001f1510 } else { 0x00b0d948 });
                        if !brush.is_null() {
                            let rect=RECT{left:0,top:0,right:w,bottom:t};
                            FillRect(dc,&rect,brush);
                            DeleteObject(brush);
                        }
                        if i==4 {
                            let accent=CreateSolidBrush(0x00b0d948);
                            if !accent.is_null() {
                                let mark=RECT{left:0,top:0,right:4,bottom:t};
                                FillRect(dc,&mark,accent);
                                let diamond=[POINT{x:18,y:7},POINT{x:27,y:16},POINT{x:18,y:25},POINT{x:9,y:16}];
                                let old=SelectObject(dc,accent);
                                Polygon(dc,diamond.as_ptr(),4);
                                SelectObject(dc,old);
                                DeleteObject(accent);
                            }
                            SetBkMode(dc,TRANSPARENT as i32);
                            SetTextColor(dc,0x00f7ede5);
                            let text: Vec<u16>="OSAFARM".encode_utf16().collect();
                            TextOutW(dc,36,8,text.as_ptr(),text.len() as i32);
                        }
                        EndPaint(bar,&ps);
                    }
            return 0;
        }
        if msg == WM_ERASEBKGND { return 1; }
        if msg == WM_NCHITTEST { return HTTRANSPARENT as LRESULT; }
        DefWindowProcW(bar,msg,wp,lp)
    }
    pub struct Outline { bars: [HWND; 5], geometry: [Option<(i32,i32,i32,i32)>; 5] }
    impl Default for Outline {
        fn default() -> Self { Self { bars: [std::ptr::null_mut(); 5], geometry: [None; 5] } }
    }
    impl Outline {
        pub fn hide(&mut self) {
            unsafe { for h in self.bars { if !h.is_null() { ShowWindow(h, SW_HIDE); } } }
            self.geometry = [None; 5];
        }
        pub fn update(&mut self, target: Option<isize>) {
            unsafe {
                let Some(target) = target else { self.hide(); return; };
                let h = target as HWND;
                let mut r: RECT = std::mem::zeroed();
                if IsWindow(h)==0 || IsIconic(h)!=0 || IsWindowVisible(h)==0 || GetWindowRect(h,&mut r)==0 { self.hide(); return; }
                let w=r.right-r.left; let t=r.bottom-r.top;
                if w<8 || t<8 { self.hide(); return; }
                let class: Vec<u16> = "OsaFarmOverlay".encode_utf16().chain(Some(0)).collect();
                let mut wc: WNDCLASSW = std::mem::zeroed();
                wc.lpfnWndProc=Some(paint_proc);
                wc.lpszClassName=class.as_ptr();
                RegisterClassW(&wc);
                let logo_fits = w >= 180 && t >= 80;
                let positions=[(r.left,r.top,w,2),(r.left,r.bottom-2,w,2),(r.left,r.top,2,t),(r.right-2,r.top,2,t),(r.left+12,r.top+36,156,32)];
                let mut cursor: POINT = std::mem::zeroed();
                let cursor_ok = GetCursorPos(&mut cursor)!=0;
                for (i,(x,y,w,t)) in positions.into_iter().enumerate() {
                    if self.bars[i].is_null() {
                        self.bars[i]=CreateWindowExW(WS_EX_LAYERED|WS_EX_TRANSPARENT|WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW, class.as_ptr(), std::ptr::null(), WS_POPUP, x,y,w,t,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());
                        if self.bars[i].is_null() { continue; }
                        SetWindowLongPtrW(self.bars[i],GWLP_USERDATA,i as isize);
                        SetLayeredWindowAttributes(self.bars[i],0,255,LWA_ALPHA);
                    }
                    let bar=self.bars[i];
                    if i==4 && (!logo_fits || (cursor_ok && cursor.x>=x-8 && cursor.x<x+w+8 && cursor.y>=y-8 && cursor.y<y+t+8)) {
                        if self.geometry[i].take().is_some() { ShowWindow(bar, SW_HIDE); }
                        continue;
                    }
                    if self.geometry[i] == Some((x,y,w,t)) { continue; }
                    if SetWindowPos(bar, HWND_TOPMOST,x,y,w,t,SWP_NOACTIVATE|SWP_SHOWWINDOW)==0 { continue; }
                    self.geometry[i] = Some((x,y,w,t));
                    InvalidateRect(bar,std::ptr::null(),0);
                    UpdateWindow(bar);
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
