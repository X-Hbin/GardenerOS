// 获取应用程序数量
pub fn get_num_app() -> usize {
    unsafe extern "C" {
        fn _num_app();
    }

    unsafe {
        (_num_app as *const () as *const usize).read_volatile()
    }
}

// 根据编号获取应用程序 ELF 数据
pub fn get_app_data(app_id: usize) -> &'static [u8] {
    unsafe extern "C" {
        fn _num_app();
    }

    let num_app_ptr = _num_app as *const () as *const usize;

    let num_app = get_num_app();

    let app_start = unsafe {
        core::slice::from_raw_parts(
            num_app_ptr.add(1),
            num_app + 1,
        )
    };

    assert!(app_id < num_app);

    unsafe {
        core::slice::from_raw_parts(
            app_start[app_id] as *const u8,
            app_start[app_id + 1] - app_start[app_id],
        )
    }
}

// 根据应用程序名称获取 ELF 数据
pub fn get_app_data_by_name(
    name: &str,
) -> Option<&'static [u8]> {

    unsafe extern "C" {
        fn _app_names();
    }

    let num_app = get_num_app();

    let app_names_ptr =
        _app_names as *const () as *const usize;

    let app_names = unsafe {
        core::slice::from_raw_parts(
            app_names_ptr,
            num_app,
        )
    };

    for i in 0..num_app {
        let app_name = unsafe {
            core::ffi::CStr::from_ptr(
                app_names[i] as *const u8
            )
        };

        if app_name.to_str().unwrap() == name {
            return Some(get_app_data(i));
        }
    }

    None
}