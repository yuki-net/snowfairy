// view が raw RPC を直接呼んでいる。
struct Client;

impl Client {
    fn send_request(&self, id: u32) {
        let _ = id;
    }
}

fn render(client: &Client) {
    client.send_request(1);
}

fn main() {}
