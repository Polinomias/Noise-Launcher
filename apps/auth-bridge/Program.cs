using System.IO.Pipes;
using System.Text;
using System.Text.Json;

namespace NoiseAuthBridge;

internal static class Program
{
    private static async Task<int> Main(string[] args)
    {
        var pipeName = ResolvePipeName(args);
        if (string.IsNullOrWhiteSpace(pipeName))
        {
            Console.Error.WriteLine("Usage: NoiseAuthBridge.exe --pipe <pipe-name>");
            return 2;
        }

        using var cts = new CancellationTokenSource();
        Console.CancelKeyPress += (_, e) =>
        {
            e.Cancel = true;
            cts.Cancel();
        };

        var wamService = new WamAuthService();

        try
        {
            // PipeOptions.CurrentUserOnly restricts the Windows Named Pipe DACL
            // exclusively to the current Windows user SID (pipeSecurity must be omitted).
            using var server = new NamedPipeServerStream(
                pipeName,
                PipeDirection.InOut,
                1,
                PipeTransmissionMode.Byte,
                PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly,
                4096,
                4096);

            Console.Error.WriteLine(
                $"[NoiseAuthBridge] pid={Environment.ProcessId} listening on pipe={pipeName}");

            await server.WaitForConnectionAsync(cts.Token);
            Console.Error.WriteLine(
                $"[NoiseAuthBridge] client connected on pipe={pipeName}");

            using var reader = new StreamReader(
                server,
                Encoding.UTF8,
                detectEncodingFromByteOrderMarks: false,
                leaveOpen: true);
            using var writer = new StreamWriter(
                server,
                new UTF8Encoding(false),
                leaveOpen: true)
            {
                AutoFlush = true
            };

            while (!cts.IsCancellationRequested && server.IsConnected)
            {
                var line = await reader.ReadLineAsync(cts.Token);
                if (line is null)
                {
                    break;
                }

                BridgeResponse response;
                try
                {
                    var req = JsonSerializer.Deserialize<BridgeRequest>(line);
                    if (req is null || string.IsNullOrWhiteSpace(req.Action))
                    {
                        response = BridgeResponse.Failure(
                            string.Empty,
                            "INVALID_REQUEST",
                            "Malformed JSON request.");
                    }
                    else
                    {
                        Console.Error.WriteLine(
                            $"[NoiseAuthBridge] action={req.Action} reqId={req.Id}");
                        response = await HandleRequestAsync(req, wamService, cts.Token);
                        Console.Error.WriteLine(
                            $"[NoiseAuthBridge] completed action={req.Action} ok={response.Ok} errorCode={response.ErrorCode ?? "none"}");
                    }
                }
                catch (JsonException ex)
                {
                    Console.Error.WriteLine($"[NoiseAuthBridge] invalid JSON: {ex.Message}");
                    response = BridgeResponse.Failure(
                        string.Empty,
                        "INVALID_JSON",
                        "Failed to parse JSON request.");
                }

                var json = JsonSerializer.Serialize(response);
                await writer.WriteLineAsync(json);
            }

            return 0;
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine($"[NoiseAuthBridge] fatal error: {ex.GetType().Name}: {ex.Message}");
            return 1;
        }
    }

    private static async Task<BridgeResponse> HandleRequestAsync(
        BridgeRequest req,
        WamAuthService wam,
        CancellationToken ct)
    {
        switch (req.Action)
        {
            case "ping":
            case "check_wam":
                return new BridgeResponse
                {
                    Id = req.Id,
                    Ok = true,
                    WamAvailable = wam.IsWamSupported()
                };

            case "acquire_interactive":
                if (string.IsNullOrWhiteSpace(req.ClientId))
                {
                    return BridgeResponse.Failure(req.Id, "MISSING_CLIENT_ID", "clientId is required.");
                }
                return await wam.AcquireInteractiveAsync(req.Id, req.ClientId, req.ParentHwnd, ct);

            case "acquire_silent":
                if (string.IsNullOrWhiteSpace(req.ClientId))
                {
                    return BridgeResponse.Failure(req.Id, "MISSING_CLIENT_ID", "clientId is required.");
                }
                return await wam.AcquireSilentAsync(req.Id, req.ClientId, req.AccountId, ct);

            case "logout":
                if (string.IsNullOrWhiteSpace(req.ClientId))
                {
                    return BridgeResponse.Failure(req.Id, "MISSING_CLIENT_ID", "clientId is required.");
                }
                return await wam.LogoutAsync(req.Id, req.ClientId, req.AccountId);

            default:
                return BridgeResponse.Failure(req.Id, "UNKNOWN_ACTION", $"Unsupported action: {req.Action}");
        }
    }

    private static string? ResolvePipeName(string[] args)
    {
        for (var i = 0; i < args.Length - 1; i++)
        {
            if (string.Equals(args[i], "--pipe", StringComparison.OrdinalIgnoreCase))
            {
                return args[i + 1];
            }
        }
        return null;
    }
}
