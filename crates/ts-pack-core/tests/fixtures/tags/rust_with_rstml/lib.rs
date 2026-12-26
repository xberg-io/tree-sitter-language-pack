mod ui {}

pub struct Panel;
pub enum Mode { Dark }
pub union Raw { byte: u8 }
type Id = u32;

pub trait Draw {
    fn draw(&self);
}

impl Draw for Panel {
    fn draw(&self) {
        helper();
        self.update();
        println!("x");
    }
}

impl Panel {
    fn update(&self) {}
}

macro_rules! ping {
    () => {};
}

fn helper() {}
