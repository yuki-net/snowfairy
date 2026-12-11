// view はサービス層の API だけを使う。
struct Service;

impl Service {
    fn load(&self) -> Vec<u8> {
        Vec::new()
    }
}

fn render(service: &Service) -> usize {
    service.load().len()
}

fn main() {}
