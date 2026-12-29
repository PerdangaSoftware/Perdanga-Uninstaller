using System.Collections.Generic;
using System.Text.Json;

namespace PerdangaBridge
{
    internal sealed class BridgeRequest
    {
        public string Id { get; set; } = string.Empty;
        public string Cmd { get; set; } = string.Empty;
        public JsonElement? Payload { get; set; }
    }

    internal sealed class BridgeMessage
    {
        public string Id { get; set; } = string.Empty;
        public string Type { get; set; } = string.Empty;
        public object Data { get; set; }
    }

    internal sealed class AppItemDto
    {
        public string Id { get; set; } = string.Empty;
        public string Name { get; set; } = string.Empty;
        public string Publisher { get; set; } = string.Empty;
        public string Version { get; set; } = string.Empty;
        public long SizeKb { get; set; }
        public string InstallDate { get; set; } = string.Empty;
        public string InstallLocation { get; set; } = string.Empty;
        public bool UninstallPossible { get; set; }
        public bool QuietUninstallPossible { get; set; }
        public string Category { get; set; } = "apps";
        public string CertStatus { get; set; } = "none";
        public string CertInfo { get; set; } = string.Empty;
        public bool IsStoreApp { get; set; }
        public bool IsRegistered { get; set; } = true;
        public string RegistryPath { get; set; } = string.Empty;
        public string UninstallString { get; set; } = string.Empty;
        public string QuietUninstallString { get; set; } = string.Empty;
        public string Arch { get; set; } = string.Empty;
        public string IconBase64 { get; set; } = string.Empty;
    }

    internal sealed class UninstallResultDto
    {
        public string AppId { get; set; } = string.Empty;
        public string AppName { get; set; } = string.Empty;
        public string Status { get; set; } = string.Empty;
        public bool Success { get; set; }
        public string Error { get; set; }
        public List<UninstallResultDto> Items { get; set; }
    }

    internal sealed class RegistryPreviewNodeDto
    {
        public string Kind { get; set; } = string.Empty;
        public string Name { get; set; } = string.Empty;
        public string Data { get; set; } = string.Empty;
        public List<RegistryPreviewNodeDto> Children { get; set; }
    }

    internal sealed class LeftoverItemDto
    {
        public string Id { get; set; } = string.Empty;
        public string Category { get; set; } = string.Empty;
        public string Kind { get; set; } = string.Empty;
        public string Path { get; set; } = string.Empty;
        public string ValueName { get; set; } = string.Empty;
        public string ValueData { get; set; } = string.Empty;
        public string Confidence { get; set; } = string.Empty;
        public long SizeBytes { get; set; }
        public string ModifiedDate { get; set; } = string.Empty;
        public List<RegistryPreviewNodeDto> Children { get; set; }
    }

    internal sealed class ScanLeftoversResultDto
    {
        public List<LeftoverItemDto> Items { get; set; } = new();
        public int TotalFolders { get; set; }
        public int TotalFiles { get; set; }
        public long TotalFileBytes { get; set; }
    }

    internal sealed class DeleteFailureDto
    {
        public string Id { get; set; } = string.Empty;
        public string Path { get; set; } = string.Empty;
        public string Error { get; set; } = string.Empty;
    }

    internal sealed class DeleteLeftoversResultDto
    {
        public int DeletedCount { get; set; }
        public int AlreadyGoneCount { get; set; }
        public string BackupDir { get; set; } = string.Empty;
        public List<DeleteFailureDto> Failed { get; set; } = new();
    }
}
