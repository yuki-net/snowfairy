// 状態は描画の前に変え、notify は描画の外で呼ぶ。
trait Render {
    fn render(&mut self);
}

struct Context;

impl Context {
    fn notify(&self) {}
}

struct Preview {
    value: u32,
}

impl Preview {
    fn set_value(&mut self, cx: &Context, value: u32) {
        self.value = value;
        cx.notify();
    }
}

impl Render for Preview {
    fn render(&mut self) {
        let _ = self.value;
    }
}

fn main() {}
