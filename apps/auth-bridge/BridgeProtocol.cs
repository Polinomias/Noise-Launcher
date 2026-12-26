using System.Text.Json.Serialization;

namespace NoiseAuthBridge;

public sealed class BridgeRequest
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("action")]
    public string Action { get; set; } = string.Empty;

    [JsonPropertyName("clientId")]
    public string? ClientId { get; set; }

    [JsonPropertyName("parentHwnd")]
    public long? ParentHwnd { get; set; }

    [JsonPropertyName("accountId")]
    public string? AccountId { get; set; }
}

public sealed class BridgeResponse
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("ok")]
    public bool Ok { get; set; }

    [JsonPropertyName("errorCode")]
    public string? ErrorCode { get; set; }

    [JsonPropertyName("errorMessage")]
    public string? ErrorMessage { get; set; }

    [JsonPropertyName("wamAvailable")]
    public bool? WamAvailable { get; set; }

    [JsonPropertyName("accessToken")]
    public string? AccessToken { get; set; }

    [JsonPropertyName("accountId")]
    public string? AccountId { get; set; }

    [JsonPropertyName("username")]
    public string? Username { get; set; }

    [JsonPropertyName("expiresOn")]
    public string? ExpiresOn { get; set; }

    public static BridgeResponse Success(string id) => new() { Id = id, Ok = true };

    public static BridgeResponse Failure(string id, string code, string message) => new()
    {
        Id = id,
        Ok = false,
        ErrorCode = code,
        ErrorMessage = message
    };
}
