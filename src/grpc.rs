//! Minimal client for the single `SpaceX.API.Device.Device/Handle` RPC that
//! both the dish and the router expose.

use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use tonic::codegen::http::uri::PathAndQuery;
use tonic::transport::{Channel, Endpoint};

use crate::proto::{Empty, Request, Response, request, response};

const HANDLE: &str = "/SpaceX.API.Device.Device/Handle";

#[derive(Clone)]
pub struct DeviceClient {
    grpc: tonic::client::Grpc<Channel>,
}

impl DeviceClient {
    /// `addr` is `host:port`. The channel connects lazily and reconnects on
    /// its own, so a device that is offline at startup is picked up later.
    pub fn new(addr: &str) -> Result<Self> {
        let channel = Endpoint::from_shared(format!("http://{addr}"))
            .with_context(|| format!("invalid device address {addr:?}"))?
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(5))
            .connect_lazy();
        Ok(Self { grpc: tonic::client::Grpc::new(channel) })
    }

    pub async fn call(&self, kind: request::Kind) -> Result<response::Kind> {
        let mut grpc = self.grpc.clone();
        grpc.ready().await.map_err(|e| anyhow!("device unreachable: {e}"))?;
        let codec = tonic_prost::ProstCodec::<Request, Response>::default();
        let req = Request { id: 0, kind: Some(kind) };
        let resp = grpc
            .unary(tonic::Request::new(req), PathAndQuery::from_static(HANDLE), codec)
            .await
            .map_err(|s| anyhow!("{}: {}", s.code(), s.message()))?
            .into_inner();
        resp.kind.ok_or_else(|| anyhow!("empty response"))
    }
}

/// Expands to a typed call: `fetch!(client, GetStatus => DishGetStatus)`.
macro_rules! fetch {
    ($client:expr, $req:ident => $resp:ident) => {
        match $client.call($crate::proto::request::Kind::$req(Empty {})).await? {
            response::Kind::$resp(r) => Ok(r),
            _ => Err(anyhow!(concat!("unexpected response to ", stringify!($req)))),
        }
    };
}

impl DeviceClient {
    pub async fn dish_status(&self) -> Result<crate::proto::DishGetStatusResponse> {
        fetch!(self, GetStatus => DishGetStatus)
    }
    pub async fn dish_history(&self) -> Result<crate::proto::DishGetHistoryResponse> {
        fetch!(self, GetHistory => DishGetHistory)
    }
    pub async fn dish_obstruction_map(&self) -> Result<crate::proto::DishGetObstructionMapResponse> {
        fetch!(self, DishGetObstructionMap => DishGetObstructionMap)
    }
    pub async fn wifi_status(&self) -> Result<crate::proto::WifiGetStatusResponse> {
        fetch!(self, GetStatus => WifiGetStatus)
    }
    pub async fn wifi_clients(&self) -> Result<crate::proto::WifiGetClientsResponse> {
        fetch!(self, WifiGetClients => WifiGetClients)
    }
    pub async fn wifi_radio_stats(&self) -> Result<crate::proto::GetRadioStatsResponse> {
        fetch!(self, GetRadioStats => GetRadioStats)
    }
}
