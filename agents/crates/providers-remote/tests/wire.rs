// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Each wire format against a loopback fake server, through the provider
//! trait the engine's gateway calls: streaming, fallback and usage.

mod fake;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fake::{Reply, serve, sse, status};
use futures_util::StreamExt;
use isonomic_inference_core::{ChatChunk, ChatMessage, ChatRequest, ToolCallAssembler};
use isonomic_provider::{GatewayError, InferenceProvider};
use model_router::{Pause, RetryPolicy, Usage, UsageBook, UsageKey};
use providers_remote::eventstream::encode;
use providers_remote::{
    BedrockAuth, Builder, InferenceSettings, MemoryCredentials, ProviderConfig, RegisteredModel,
    RemoteModels, RemoteSwitch, Secret, SecretRef, SigningKeys,
};
use serde_json::json;

struct NoPause;
impl Pause for NoPause {
    fn pause(
        &self,
        _: Duration,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        Box::pin(std::future::ready(()))
    }
}

fn fixed_now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_764_806_400)
}

fn credentials() -> Arc<MemoryCredentials> {
    let mut c = MemoryCredentials::default();
    c.secrets.insert("vault:k".into(), Secret::new("live-key"));
    c.profiles.insert(
        "work".into(),
        SigningKeys {
            access_key_id: "AKIDTEST".into(),
            secret_access_key: Secret::new("secret"),
            session_token: Some(Secret::new("session")),
        },
    );
    Arc::new(c)
}

fn builder(host: Option<String>) -> Builder {
    Builder {
        http: reqwest::Client::new(),
        credentials: credentials(),
        retry: RetryPolicy {
            retries: 1,
            backoff: Duration::from_millis(1),
        },
        pause: Arc::new(NoPause),
        now: fixed_now,
        host_override: host,
    }
}

fn model(provider: &str, id: &str, label: &str) -> RegisteredModel {
    RegisteredModel {
        provider: provider.into(),
        remote_id: id.into(),
        label: label.into(),
        context_tokens: Some(128_000),
    }
}

fn key() -> UsageKey {
    UsageKey {
        app: "chat".into(),
        project: Some("p".into()),
    }
}

fn req(model: &str) -> ChatRequest {
    ChatRequest {
        model: Some(model.into()),
        messages: vec![ChatMessage::text("user", "hi")],
        ..Default::default()
    }
}

fn key_ref() -> SecretRef {
    SecretRef("vault:k".into())
}

struct Setup {
    models: Arc<RemoteModels>,
    book: Arc<UsageBook>,
    switch: RemoteSwitch,
}

fn setup(settings: InferenceSettings, host: Option<String>) -> Setup {
    let book = Arc::new(UsageBook::default());
    let switch = RemoteSwitch::new(true);
    let models =
        RemoteModels::new(&settings, &builder(host), book.clone(), switch.clone()).unwrap();
    Setup {
        models,
        book,
        switch,
    }
}

async fn collect(
    p: &dyn InferenceProvider,
    r: ChatRequest,
) -> Result<Vec<ChatChunk>, GatewayError> {
    let s = p.chat(r).await?;
    s.collect::<Vec<_>>().await.into_iter().collect()
}

fn text(chunks: &[ChatChunk]) -> String {
    chunks.iter().map(|c| c.delta.as_str()).collect()
}

fn compatible(url: &str) -> ProviderConfig {
    ProviderConfig::OpenAiCompatible {
        base_url: format!("{url}/v1"),
        key: Some(key_ref()),
        headers: vec![("x-team".into(), "core".into())],
    }
}

#[tokio::test]
async fn compatible_endpoint_streams_tools_and_usage() {
    let server = serve(vec![sse(&[
        json!({"choices": [{"delta": {"content": "Hel"}}]}),
        json!({"choices": [{"delta": {"content": "lo", "tool_calls": [
            {"index": 0, "id": "c1", "function": {"name": "ls", "arguments": "{\"d\":"}}]}}]}),
        json!({"choices": [{"delta": {"tool_calls": [
            {"index": 0, "function": {"arguments": "\".\"}"}}]}, "finish_reason": "tool_calls"}]}),
        json!({"choices": [], "usage": {"prompt_tokens": 11, "completion_tokens": 6}}),
    ])])
    .await;
    let s = setup(
        InferenceSettings {
            providers: vec![("local-farm".into(), compatible(&server.url))],
            models: vec![model("local-farm", "big-model", "Big")],
            routes: vec![],
        },
        None,
    );
    let p = s.models.scoped(key());
    assert_eq!(p.models().await[0].context_length, Some(128_000));
    let chunks = collect(&p, req("Big")).await.unwrap();
    assert_eq!(text(&chunks), "Hello");
    let mut calls = ToolCallAssembler::default();
    for c in &chunks {
        calls.push(&c.tool_calls).unwrap();
    }
    let calls = calls.finish().unwrap();
    assert_eq!(
        (calls[0].name.as_str(), calls[0].arguments.as_str()),
        ("ls", "{\"d\":\".\"}")
    );
    assert_eq!(
        chunks.last().unwrap().finish_reason.as_deref(),
        Some("tool_calls")
    );
    assert_eq!(
        s.book.total(&key()),
        Usage {
            input_tokens: 11,
            output_tokens: 6
        }
    );

    let seen = &server.seen()[0];
    assert_eq!(seen.target, "/v1/chat/completions");
    assert_eq!(seen.headers["authorization"], "Bearer live-key");
    assert_eq!(seen.headers["x-team"], "core");
    let body = seen.json();
    assert_eq!(body["model"], "big-model");
    assert_eq!(body["stream"], true);
    assert_eq!(body["stream_options"]["include_usage"], true);
}

#[tokio::test]
async fn retries_then_falls_back_and_meters_the_server_that_answered() {
    let a = serve(vec![status(503, "busy"), status(503, "still busy")]).await;
    let b = serve(vec![sse(&[
        json!({"choices": [{"delta": {"content": "ok"}, "finish_reason": "stop"}]}),
        json!({"choices": [], "usage": {"prompt_tokens": 3, "completion_tokens": 1}}),
    ])])
    .await;
    let s = setup(
        InferenceSettings {
            providers: vec![
                ("a".into(), compatible(&a.url)),
                ("b".into(), compatible(&b.url)),
            ],
            models: vec![model("a", "m", "A"), model("b", "m", "B")],
            routes: vec![("Default".into(), vec!["A".into(), "B".into()])],
        },
        None,
    );
    let chunks = collect(&s.models.scoped(key()), req("Default"))
        .await
        .unwrap();
    assert_eq!(text(&chunks), "ok");
    assert_eq!(a.seen().len(), 2, "one retry on a transient failure");
    assert_eq!(
        s.book.total(&key()),
        Usage {
            input_tokens: 3,
            output_tokens: 1
        }
    );
}

#[tokio::test]
async fn a_rejected_request_is_not_sent_elsewhere() {
    let a = serve(vec![status(400, "{\"error\":\"context too long\"}")]).await;
    let b = serve(vec![]).await;
    let s = setup(
        InferenceSettings {
            providers: vec![
                ("a".into(), compatible(&a.url)),
                ("b".into(), compatible(&b.url)),
            ],
            models: vec![model("a", "m", "A"), model("b", "m", "B")],
            routes: vec![("Default".into(), vec!["A".into(), "B".into()])],
        },
        None,
    );
    let err = collect(&s.models.scoped(key()), req("Default"))
        .await
        .err()
        .unwrap();
    assert!(matches!(err, GatewayError::Protocol(_)), "{err:?}");
    assert!(b.seen().is_empty());
}

#[tokio::test]
async fn the_remote_switch_refuses_and_cuts_streams() {
    let server = serve(vec![sse(&[
        json!({"choices": [{"delta": {"content": "one"}}]}),
        json!({"choices": [{"delta": {"content": "two"}}]}),
    ])])
    .await;
    let s = setup(
        InferenceSettings {
            providers: vec![("a".into(), compatible(&server.url))],
            models: vec![model("a", "m", "A")],
            routes: vec![],
        },
        None,
    );
    let p = s.models.scoped(key());
    let mut stream = p.chat(req("A")).await.unwrap();
    assert_eq!(stream.next().await.unwrap().unwrap().delta, "one");
    s.switch.set(false);
    assert!(matches!(
        stream.next().await,
        Some(Err(GatewayError::Unavailable(_)))
    ));
    assert!(stream.next().await.is_none());
    assert!(matches!(
        p.chat(req("A")).await,
        Err(GatewayError::Unavailable(_))
    ));
}

fn frame(event: &str, payload: serde_json::Value) -> Vec<u8> {
    encode(
        &[(":message-type", "event"), (":event-type", event)],
        payload.to_string().as_bytes(),
    )
}

fn event_stream(frames: Vec<Vec<u8>>) -> Reply {
    Reply {
        status: 200,
        content_type: "application/vnd.amazon.eventstream",
        body: frames.concat(),
    }
}

fn converse_reply() -> Reply {
    event_stream(vec![
        frame("messageStart", json!({"role": "assistant"})),
        frame(
            "contentBlockDelta",
            json!({"contentBlockIndex": 0, "delta": {"text": "Hi"}}),
        ),
        frame(
            "contentBlockStart",
            json!({"contentBlockIndex": 1,
            "start": {"toolUse": {"toolUseId": "t1", "name": "ls"}}}),
        ),
        frame(
            "contentBlockDelta",
            json!({"contentBlockIndex": 1,
            "delta": {"toolUse": {"input": "{}"}}}),
        ),
        frame("messageStop", json!({"stopReason": "tool_use"})),
        frame(
            "metadata",
            json!({"usage": {"inputTokens": 20, "outputTokens": 8}}),
        ),
    ])
}

fn signed_cloud(auth: BedrockAuth) -> InferenceSettings {
    InferenceSettings {
        providers: vec![(
            "cloud".into(),
            ProviderConfig::Bedrock {
                region: "us-east-1".into(),
                auth,
            },
        )],
        models: vec![model("cloud", "vendor.model-v1:0", "M")],
        routes: vec![],
    }
}

#[tokio::test]
async fn signed_cloud_streams_with_an_api_key() {
    let server = serve(vec![converse_reply()]).await;
    let s = setup(
        signed_cloud(BedrockAuth::ApiKey { key: key_ref() }),
        Some(server.url.clone()),
    );
    let chunks = collect(&s.models.scoped(key()), req("M")).await.unwrap();
    assert_eq!(text(&chunks), "Hi");
    assert_eq!(chunks[1].tool_calls[0].id.as_deref(), Some("t1"));
    assert_eq!(
        chunks.last().unwrap().finish_reason.as_deref(),
        Some("tool_calls")
    );
    assert_eq!(
        s.book.total(&key()),
        Usage {
            input_tokens: 20,
            output_tokens: 8
        }
    );
    let seen = &server.seen()[0];
    assert_eq!(seen.target, "/model/vendor.model-v1%3A0/converse-stream");
    assert_eq!(seen.headers["authorization"], "Bearer live-key");
    assert_eq!(seen.json()["messages"][0]["content"][0]["text"], "hi");
}

#[tokio::test]
async fn signed_cloud_signs_with_a_profile() {
    let server = serve(vec![converse_reply()]).await;
    let s = setup(
        signed_cloud(BedrockAuth::Profile {
            name: "work".into(),
        }),
        Some(server.url.clone()),
    );
    collect(&s.models.scoped(key()), req("M")).await.unwrap();
    let seen = &server.seen()[0];
    let auth = &seen.headers["authorization"];
    assert!(
        auth.starts_with(
            "AWS4-HMAC-SHA256 Credential=AKIDTEST/20251204/us-east-1/bedrock/aws4_request, \
         SignedHeaders=content-type;host;x-amz-date;x-amz-security-token, Signature="
        ),
        "{auth}"
    );
    assert_eq!(seen.headers["x-amz-date"], "20251204T000000Z");
    assert_eq!(seen.headers["x-amz-security-token"], "session");
}

#[tokio::test]
async fn an_exception_before_any_text_moves_to_the_next_provider() {
    let a = serve(vec![event_stream(vec![encode(
        &[
            (":message-type", "exception"),
            (":exception-type", "accessDeniedException"),
        ],
        b"{\"message\":\"no access to this model\"}",
    )])])
    .await;
    let b = serve(vec![sse(&[
        json!({"choices": [{"delta": {"content": "fallback"}}]}),
    ])])
    .await;
    let mut settings = signed_cloud(BedrockAuth::ApiKey { key: key_ref() });
    settings.providers.push(("b".into(), compatible(&b.url)));
    settings.models.push(model("b", "m", "B"));
    settings.routes = vec![("Default".into(), vec!["M".into(), "B".into()])];
    let s = setup(settings, Some(a.url.clone()));
    let chunks = collect(&s.models.scoped(key()), req("Default"))
        .await
        .unwrap();
    assert_eq!(text(&chunks), "fallback");
    assert_eq!(a.seen().len(), 1, "unavailable is not retried");
}

fn token_cloud() -> ProviderConfig {
    ProviderConfig::Vertex {
        project: "proj".into(),
        location: "us-central1".into(),
        credentials: key_ref(),
    }
}

#[tokio::test]
async fn token_cloud_native_models_stream_with_usage() {
    let server = serve(vec![sse(&[
        json!({"candidates": [{"content": {"role": "model", "parts": [{"text": "Bon"}]}}],
               "usageMetadata": {"promptTokenCount": 5, "candidatesTokenCount": 1}}),
        json!({"candidates": [{"content": {"role": "model", "parts": [{"text": "jour"}]},
               "finishReason": "STOP"}],
               "usageMetadata": {"promptTokenCount": 5, "candidatesTokenCount": 2}}),
    ])])
    .await;
    let s = setup(
        InferenceSettings {
            providers: vec![("tc".into(), token_cloud())],
            models: vec![model("tc", "fast-1", "F")],
            routes: vec![],
        },
        Some(server.url.clone()),
    );
    let chunks = collect(&s.models.scoped(key()), req("F")).await.unwrap();
    assert_eq!(text(&chunks), "Bonjour");
    assert_eq!(
        chunks.last().unwrap().finish_reason.as_deref(),
        Some("stop")
    );
    assert_eq!(
        s.book.total(&key()),
        Usage {
            input_tokens: 5,
            output_tokens: 2
        }
    );
    let seen = &server.seen()[0];
    assert_eq!(
        seen.target,
        "/v1/projects/proj/locations/us-central1/publishers/google/models/fast-1:streamGenerateContent?alt=sse"
    );
    assert_eq!(seen.headers["authorization"], "Bearer live-key");
    assert_eq!(seen.json()["contents"][0]["parts"][0]["text"], "hi");
}

#[tokio::test]
async fn token_cloud_partner_models_use_chat_completions() {
    let server = serve(vec![sse(&[
        json!({"choices": [{"delta": {"content": "x"}}]}),
    ])])
    .await;
    let s = setup(
        InferenceSettings {
            providers: vec![("tc".into(), token_cloud())],
            models: vec![model("tc", "partner/model-2", "P")],
            routes: vec![],
        },
        Some(server.url.clone()),
    );
    collect(&s.models.scoped(key()), req("P")).await.unwrap();
    let seen = &server.seen()[0];
    assert_eq!(
        seen.target,
        "/v1/projects/proj/locations/us-central1/endpoints/openapi/chat/completions"
    );
    assert_eq!(seen.json()["model"], "partner/model-2");
}

#[tokio::test]
async fn catalogue_endpoints_use_the_key_header() {
    let server = serve(vec![
        sse(&[json!({"choices": [{"delta": {"content": "a"}}]})]),
        sse(&[json!({"choices": [{"delta": {"content": "b"}}]})]),
    ])
    .await;
    let catalogue = |v: Option<&str>| ProviderConfig::AzureFoundry {
        endpoint: format!("{}/", server.url),
        key: key_ref(),
        api_version: v.map(str::to_owned),
    };
    let s = setup(
        InferenceSettings {
            providers: vec![
                ("versioned".into(), catalogue(Some("2024-05-01-preview"))),
                ("v1".into(), catalogue(None)),
            ],
            models: vec![model("versioned", "m", "V"), model("v1", "m", "W")],
            routes: vec![],
        },
        None,
    );
    let p = s.models.scoped(key());
    assert_eq!(text(&collect(&p, req("V")).await.unwrap()), "a");
    assert_eq!(text(&collect(&p, req("W")).await.unwrap()), "b");
    let seen = server.seen();
    assert_eq!(
        seen[0].target,
        "/models/chat/completions?api-version=2024-05-01-preview"
    );
    assert_eq!(seen[1].target, "/openai/v1/chat/completions");
    assert_eq!(seen[0].headers["api-key"], "live-key");
    assert!(!seen[0].headers.contains_key("authorization"));
}
