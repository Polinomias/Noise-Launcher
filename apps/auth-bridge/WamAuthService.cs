using System.Runtime.InteropServices;
using Microsoft.Identity.Client;
using Microsoft.Identity.Client.Broker;

namespace NoiseAuthBridge;

/// <summary>
/// Wraps MSAL.NET + Windows Web Account Manager (WAM) exclusively.
/// Never falls back to browser, device-code, or embedded webview flows.
/// </summary>
public sealed class WamAuthService
{
    private static readonly string[] Scopes = ["XboxLive.signin"];

    public bool IsWamSupported()
    {
        // WAM requires Windows 10/11 and an interactive user desktop session.
        return OperatingSystem.IsWindowsVersionAtLeast(10, 0, 17763)
               && Environment.UserInteractive;
    }

    private static IPublicClientApplication BuildClient(string clientId)
    {
        if (string.IsNullOrWhiteSpace(clientId))
        {
            throw new ArgumentException("Microsoft ClientId is required.", nameof(clientId));
        }

        var redirectUri = $"ms-appx-web://microsoft.aad.brokerplugin/{clientId}";
        var brokerOptions = new BrokerOptions(BrokerOptions.OperatingSystems.Windows)
        {
            ListOperatingSystemAccounts = true,
            Title = "Noise Launcher — Microsoft Sign-In"
        };

        return PublicClientApplicationBuilder
            .Create(clientId)
            .WithAuthority(AzureCloudInstance.AzurePublic, "consumers")
            .WithRedirectUri(redirectUri)
            .WithBroker(brokerOptions)
            .Build();
    }

    public async Task<BridgeResponse> AcquireInteractiveAsync(
        string requestId,
        string clientId,
        long? parentHwnd,
        CancellationToken ct)
    {
        if (!IsWamSupported())
        {
            return BridgeResponse.Failure(
                requestId,
                "WAM_UNAVAILABLE",
                "Windows Web Account Manager (WAM) requires an interactive Windows 10/11 session.");
        }

        try
        {
            var app = BuildClient(clientId);
            var hwnd = parentHwnd.HasValue && parentHwnd.Value != 0
                ? new IntPtr(parentHwnd.Value)
                : GetConsoleOrDesktopFallbackHwnd();

            var result = await app
                .AcquireTokenInteractive(Scopes)
                .WithParentActivityOrWindow(hwnd)
                .ExecuteAsync(ct);

            return new BridgeResponse
            {
                Id = requestId,
                Ok = true,
                WamAvailable = true,
                AccessToken = result.AccessToken,
                AccountId = result.Account?.HomeAccountId?.Identifier,
                Username = result.Account?.Username,
                ExpiresOn = result.ExpiresOn.ToString("O")
            };
        }
        catch (MsalClientException ex) when (
            ex.ErrorCode == MsalError.AuthenticationCanceledError ||
            ex.ErrorCode == "access_denied")
        {
            return BridgeResponse.Failure(requestId, "AUTH_CANCELLED", "Sign-in was cancelled by the user.");
        }
        catch (MsalServiceException ex)
        {
            return BridgeResponse.Failure(requestId, $"MSAL_SERVICE_{ex.ErrorCode}", ex.Message);
        }
        catch (MsalException ex)
        {
            return BridgeResponse.Failure(requestId, $"MSAL_{ex.ErrorCode}", ex.Message);
        }
    }

    public async Task<BridgeResponse> AcquireSilentAsync(
        string requestId,
        string clientId,
        string? accountId,
        CancellationToken ct)
    {
        if (!IsWamSupported())
        {
            return BridgeResponse.Failure(
                requestId,
                "WAM_UNAVAILABLE",
                "Windows Web Account Manager (WAM) is unavailable in this session.");
        }

        try
        {
            var app = BuildClient(clientId);
            var accounts = await app.GetAccountsAsync();
            var target = !string.IsNullOrWhiteSpace(accountId)
                ? accounts.FirstOrDefault(a => a.HomeAccountId?.Identifier == accountId)
                : accounts.FirstOrDefault();

            if (target is null)
            {
                return BridgeResponse.Failure(requestId, "NO_CACHED_ACCOUNT", "No cached WAM account found.");
            }

            var result = await app.AcquireTokenSilent(Scopes, target).ExecuteAsync(ct);
            return new BridgeResponse
            {
                Id = requestId,
                Ok = true,
                WamAvailable = true,
                AccessToken = result.AccessToken,
                AccountId = result.Account?.HomeAccountId?.Identifier,
                Username = result.Account?.Username,
                ExpiresOn = result.ExpiresOn.ToString("O")
            };
        }
        catch (MsalUiRequiredException)
        {
            return BridgeResponse.Failure(requestId, "INTERACTION_REQUIRED", "Interactive WAM sign-in is required.");
        }
        catch (MsalException ex)
        {
            return BridgeResponse.Failure(requestId, $"MSAL_{ex.ErrorCode}", ex.Message);
        }
    }

    public async Task<BridgeResponse> LogoutAsync(string requestId, string clientId, string? accountId)
    {
        try
        {
            var app = BuildClient(clientId);
            var accounts = await app.GetAccountsAsync();
            foreach (var account in accounts)
            {
                if (string.IsNullOrWhiteSpace(accountId) ||
                    account.HomeAccountId?.Identifier == accountId)
                {
                    await app.RemoveAsync(account);
                }
            }
            return BridgeResponse.Success(requestId);
        }
        catch (Exception ex)
        {
            return BridgeResponse.Failure(requestId, "LOGOUT_FAILED", ex.Message);
        }
    }

    private static IntPtr GetConsoleOrDesktopFallbackHwnd()
    {
        var foreground = GetForegroundWindow();
        return foreground != IntPtr.Zero ? foreground : GetDesktopWindow();
    }

    [DllImport("user32.dll")]
    private static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    private static extern IntPtr GetDesktopWindow();
}
