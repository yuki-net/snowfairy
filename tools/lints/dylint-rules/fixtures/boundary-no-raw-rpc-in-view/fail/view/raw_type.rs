// view が wire の型を直接使っている。
struct RequestBody {
    bytes: Vec<u8>,
}

fn render(body: RequestBody) -> usize {
    body.bytes.len()
}

fn main() {}
