#![no_std]
#![no_main]

#[macro_use]
extern crate user_lib;

#[unsafe(no_mangle)]
fn main() -> i32 {
    let a = 20;
    let b = 30;

    println!("Custom Application");
    println!("{} + {} = {}", a, b, a + b);

    0
}