#[cfg(windows)]
mod platform {
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
    use windows_sys::Win32::Graphics::Dwm::DwmFlush;
    unsafe fn present(bar: HWND, i: usize, x:i32,y:i32,w:i32,t:i32) -> bool {
        let dc=CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() { return false; }
        let mut info: BITMAPINFO=std::mem::zeroed();
        info.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth=w;
        info.bmiHeader.biHeight=-t;
        info.bmiHeader.biPlanes=1;
        info.bmiHeader.biBitCount=32;
        let mut bits=std::ptr::null_mut();
        let bitmap=CreateDIBSection(dc,&info,DIB_RGB_COLORS,&mut bits,std::ptr::null_mut(),0);
        if bitmap.is_null() || bits.is_null() { if !bitmap.is_null(){DeleteObject(bitmap);} DeleteDC(dc); return false; }
        let old=SelectObject(dc,bitmap);
        let pixels=std::slice::from_raw_parts_mut(bits as *mut u32,(w as usize)*(t as usize));
        pixels.fill(if i==4 {0xff10151f} else {0xff48d9b0});
        if i==4 {
            for yy in 0..t { for xx in 0..w {
                if xx<4 || (xx-18).abs()+(yy-16).abs()<=8 { pixels[(yy*w+xx) as usize]=0xff48d9b0; }
            }}
            SetBkMode(dc,TRANSPARENT as i32);
            SetTextColor(dc,0x00f7ede5);
            let text:Vec<u16>="OSAFARM".encode_utf16().collect();
            TextOutW(dc,36,8,text.as_ptr(),text.len() as i32);
            GdiFlush();
            for p in pixels { *p |= 0xff000000; }
        }
        let dest=POINT{x,y}; let src=POINT{x:0,y:0}; let size=SIZE{cx:w,cy:t};
        let blend=BLENDFUNCTION{BlendOp:0,BlendFlags:0,SourceConstantAlpha:255,AlphaFormat:1};
        let ok=UpdateLayeredWindow(bar,std::ptr::null_mut(),&dest,&size,dc,&src,0,&blend,ULW_ALPHA)!=0;
        SelectObject(dc,old); DeleteObject(bitmap); DeleteDC(dc);
        ok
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
                let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
                let logo_fits = w >= 180 && t >= 80;
                let positions=[(r.left,r.top,w,2),(r.left,r.bottom-2,w,2),(r.left,r.top,2,t),(r.right-2,r.top,2,t),(r.left+12,r.top+36,156,32)];
                let mut cursor: POINT = std::mem::zeroed();
                let cursor_ok = GetCursorPos(&mut cursor)!=0;
                let mut changed=false;
                for (i,(x,y,w,t)) in positions.into_iter().enumerate() {
                    if self.bars[i].is_null() {
                        self.bars[i]=CreateWindowExW(WS_EX_LAYERED|WS_EX_TRANSPARENT|WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW, class.as_ptr(), std::ptr::null(), WS_POPUP, x,y,w,t,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());
                        if self.bars[i].is_null() { continue; }
                        
                    }
                    let bar=self.bars[i];
                    if i==4 && (!logo_fits || (cursor_ok && cursor.x>=x-8 && cursor.x<x+w+8 && cursor.y>=y-8 && cursor.y<y+t+8)) {
                        if self.geometry[i].take().is_some() { ShowWindow(bar, SW_HIDE); changed=true; }
                        continue;
                    }
                    if self.geometry[i] == Some((x,y,w,t)) { continue; }
                    if !present(bar,i,x,y,w,t) { continue; }
                    if SetWindowPos(bar, HWND_TOPMOST,x,y,w,t,SWP_NOACTIVATE|SWP_SHOWWINDOW)==0 { continue; }
                    self.geometry[i] = Some((x,y,w,t));
                    changed=true;
                }
                if changed { let _=DwmFlush(); }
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
