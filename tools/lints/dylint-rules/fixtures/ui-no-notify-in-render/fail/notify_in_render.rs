// 描画中に notify すると次のフレームを予約してループする。
trait Render {
    fn render(&mut self);
}

struct Context;

impl Context {
    fn notify(&self) {}
}

struct Preview;

impl Render for Preview {
    fn render(&mut self) {
        let cx = Context;
        cx.notify();
    }
}

fn main() {}
