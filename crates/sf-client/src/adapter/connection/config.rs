use super::*;

#[derive(Clone)]
pub struct QuicConnectionConfig {
    pub address: SocketAddr,
    pub server_name: String,
    pub certificate: CertificateDer<'static>,
    pub hello: HelloRequest,
    /// 接続先 Workspace。None は認証後に Host の選択へ従う。
    pub workspace_id: Option<WorkspaceId>,
    /// 接続先 Host の永続 ID。認証応答または保存済み profile から得る。
    pub host_id: Option<String>,
    /// 認証に使う発行済み credential。
    pub credential: Arc<CredentialHandle>,
}

impl QuicConnectionConfig {
    /// 招待はこの一回だけ交換し、再接続には発行済み credential を使う。
    pub async fn pair(
        address: SocketAddr,
        server_name: String,
        certificate: CertificateDer<'static>,
        hello: HelloRequest,
        workspace_id: Option<WorkspaceId>,
        token: &[u8; SECRET_BYTES],
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let mut client = QuicClient::connect(
            address,
            &server_name,
            certificate.clone(),
            ClientLimits::default(),
        )
        .await?;
        client
            .send(&ClientMessage::Auth(AuthRequest::pairing_token(
                hello.clone(),
                workspace_id.clone(),
                token,
            )))
            .await?;
        let message = tokio::time::timeout(Duration::from_secs(10), client.recv()).await??;
        let ServerMessage::Accepted(mut accepted) = message else {
            return Err("ペアリングが拒否されました".into());
        };
        if accepted.hello.protocol != CURRENT_PROTOCOL {
            return Err("Protocolが一致しません".into());
        }
        // token に結び付いた Workspace を Host の応答から採用する。
        let workspace_id = accepted.hello.workspace_id.clone().or(workspace_id);
        let host_id = accepted.hello.host_id.clone();
        let mut issued = accepted
            .credential
            .take()
            .ok_or("ペアリングでcredentialが発行されませんでした")?;
        let credential = Arc::new(CredentialHandle::from_parts(
            issued.credential_id()?,
            &mut issued.take_secret()?,
        ));
        Ok(Self {
            address,
            server_name,
            certificate,
            hello,
            workspace_id,
            host_id,
            credential,
        })
    }

    /// 招待リンクの指紋だけで Host に接続する。
    ///
    /// 証明書を受け取り、SHA-256 指紋が一致したときだけペアリングへ進む。
    /// 一致しなければ接続しない。
    pub async fn pair_with_fingerprint(
        address: SocketAddr,
        server_name: String,
        certificate_sha256: &str,
        hello: HelloRequest,
        workspace_id: Option<WorkspaceId>,
        token: &[u8; SECRET_BYTES],
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let certificate =
            quic::fetch_certificate(address, &server_name, ClientLimits::default()).await?;
        let actual = format!("{:x}", Sha256::digest(&certificate));
        if !actual.eq_ignore_ascii_case(certificate_sha256.trim()) {
            return Err("Host の証明書が招待の指紋と一致しません".into());
        }
        Self::pair(
            address,
            server_name,
            certificate,
            hello,
            workspace_id,
            token,
        )
        .await
    }

    /// 指定された認証材料で Host に接続し、検証済みの HelloResponse を返す。
    pub async fn verify(&self) -> Result<HelloResponse, ConnectionError> {
        let (client, hello) = self.authenticate().await?;
        client.shutdown().await;
        Ok(hello)
    }

    /// 認証済みの transport を返す。再接続でも同じ credential を使う。
    pub async fn authenticate(&self) -> Result<(QuicClient, HelloResponse), ConnectionError> {
        let mut client = QuicClient::connect(
            self.address,
            &self.server_name,
            self.certificate.clone(),
            ClientLimits::default(),
        )
        .await
        .map_err(|error| ConnectionError::Connection(error.to_string()))?;
        let message = ClientMessage::Auth(AuthRequest::device_token(
            self.hello.clone(),
            self.workspace_id.clone(),
            self.credential.id(),
            self.credential.secret_bytes(),
        ));
        client
            .send(&message)
            .await
            .map_err(|error| ConnectionError::Connection(error.to_string()))?;
        let message = tokio::time::timeout(Duration::from_secs(10), client.recv())
            .await
            .map_err(|_| ConnectionError::Connection("認証がtimeoutしました".to_owned()))?
            .map_err(|error| ConnectionError::Connection(error.to_string()))?;
        match message {
            ServerMessage::Accepted(accepted) if accepted.hello.protocol == CURRENT_PROTOCOL => {
                Ok((client, accepted.hello))
            }
            ServerMessage::Error(error) => Err(ConnectionError::Rejected(authentication_error(
                error.code.as_str(),
            ))),
            _ => Err(ConnectionError::Rejected(
                "Hostの認証が拒否されました".to_owned(),
            )),
        }
    }
}
