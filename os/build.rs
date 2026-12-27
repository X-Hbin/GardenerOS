use std::io::{Result, Write};
use std::fs::{File, read_dir};

fn main() {
    println!("cargo:rerun-if-changed=../user/src/");
    println!("cargo:rerun-if-changed={}", TARGET_PATH);
    insert_app_data().unwrap();
}

static TARGET_PATH: &str =
    "../user/target/riscv64gc-unknown-none-elf/release/";

fn insert_app_data() -> Result<()> {
    let mut f = File::create("src/link_app.S").unwrap();

    let mut apps: Vec<_> = read_dir("../user/src/bin")
        .unwrap()
        .filter_map(|entry| {
            let path = entry.ok()?.path();

            if path.is_file() && path.extension()? == "rs" {
                Some(path.file_stem()?.to_str()?.to_string())
            } else {
                None
            }
        })
        .collect();

    apps.sort();

    // 生成应用程序数量和 ELF 地址表
    writeln!(f, r#"
    .align 3
    .section .data
    .global _num_app
_num_app:
    .quad {}"#, apps.len())?;

    for i in 0..apps.len() {
        writeln!(f, "    .quad app_{}_start", i)?;
    }

    writeln!(
        f,
        "    .quad app_{}_end",
        apps.len() - 1
    )?;

    // 生成应用程序名称地址表
    writeln!(f, r#"
    .align 3
    .global _app_names
_app_names:"#)?;

    for i in 0..apps.len() {
        writeln!(f, "    .quad app_{}_name", i)?;
    }

    // 第一轮：连续嵌入所有应用程序 ELF 文件
    for (idx, app) in apps.iter().enumerate() {
        println!("app_{}: {}", idx, app);

        writeln!(f, r#"
    .section .data
    .global app_{0}_start
    .global app_{0}_end
app_{0}_start:
    .incbin "{2}{1}"
app_{0}_end:"#,
            idx, app, TARGET_PATH
        )?;
    }

    // 第二轮：统一生成应用程序名称字符串
    for (idx, app) in apps.iter().enumerate() {
        writeln!(f, r#"
    .section .data
    .global app_{0}_name
app_{0}_name:
    .string "{1}""#,
            idx, app
        )?;
    }

    Ok(())
}