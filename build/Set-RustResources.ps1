# SPDX-License-Identifier: MPL-2.0
# Stamp only the GUI binary. Cargo may hard-link the release file to its cache,
# so work on an independent copy and replace the release link after verification.
[CmdletBinding()]
param([switch]$Standalone)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$app = Join-Path $root 'Source\app'
$artifacts = if ($Standalone) { "$root\out\rust-standalone" } else { "$root\out\rust" }
$target = Join-Path $artifacts 'release\coolersync-rust.exe'
$compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (!(Test-Path -LiteralPath $target -PathType Leaf)) { throw "Build the Rust dashboard first: $target" }

# The .NET Framework compiler already used by Build-Compat generates standard
# Win32 version, group icon, individual icon and manifest resources. Never run
# either image. LoadLibraryEx maps them as data only, including for verification.
if (!('CoolerSyncBuild.DashboardResources' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;

namespace CoolerSyncBuild {
    public sealed class DashboardResources {
        [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)]
        static extern IntPtr LoadLibraryEx(string path, IntPtr reserved, uint flags);
        [DllImport("kernel32")] static extern bool FreeLibrary(IntPtr module);
        [DllImport("kernel32", CharSet=CharSet.Unicode)]
        static extern IntPtr FindResource(IntPtr module, IntPtr name, IntPtr type);
        [DllImport("kernel32")] static extern uint SizeofResource(IntPtr module, IntPtr info);
        [DllImport("kernel32")] static extern IntPtr LoadResource(IntPtr module, IntPtr info);
        [DllImport("kernel32")] static extern IntPtr LockResource(IntPtr data);
        [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)]
        static extern IntPtr BeginUpdateResource(string path, bool deleteExisting);
        [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)]
        static extern bool UpdateResource(IntPtr update, IntPtr type, IntPtr id, ushort language, byte[] bytes, int size);
        [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)]
        static extern bool EndUpdateResource(IntPtr update, bool discard);

        readonly List<Tuple<int,int,byte[]>> entries = new List<Tuple<int,int,byte[]>>();

        static IntPtr Open(string path) {
            IntPtr module = LoadLibraryEx(path, IntPtr.Zero, 0x40 | 0x20);
            if (module == IntPtr.Zero) throw new Win32Exception();
            return module;
        }
        static byte[] Read(IntPtr module, int type, int id) {
            IntPtr info = FindResource(module, (IntPtr)id, (IntPtr)type);
            if (info == IntPtr.Zero) return null;
            uint size = SizeofResource(module, info);
            IntPtr data = LockResource(LoadResource(module, info));
            if (size == 0 || data == IntPtr.Zero) throw new InvalidDataException("Empty Windows resource.");
            byte[] bytes = new byte[size];
            Marshal.Copy(data, bytes, 0, bytes.Length);
            return bytes;
        }
        byte[] Add(IntPtr module, int type, int id) {
            byte[] bytes = Read(module, type, id);
            if (bytes == null) throw new InvalidDataException("Missing Windows resource " + type + "/" + id);
            entries.Add(Tuple.Create(type, id, bytes));
            return bytes;
        }
        public DashboardResources(string carrier, string manifest) {
            IntPtr module = Open(carrier);
            try {
                if (!Add(module, 24, 1).SequenceEqual(File.ReadAllBytes(manifest)))
                    throw new InvalidDataException("Unexpected application manifest.");
                Add(module, 16, 1);
                byte[] group = Add(module, 14, 32512);
                // GRPICONDIR contains a six-byte header and 14 bytes per image.
                int count = BitConverter.ToUInt16(group, 4);
                if (count == 0 || group.Length != 6 + count * 14)
                    throw new InvalidDataException("Invalid dashboard icon group.");
                for (int i = 0; i < count; ++i)
                    Add(module, 3, BitConverter.ToUInt16(group, 6 + i * 14 + 12));
            } finally { FreeLibrary(module); }
        }
        public bool Matches(string path) {
            IntPtr module = Open(path);
            try {
                foreach (var item in entries) {
                    byte[] bytes = Read(module, item.Item1, item.Item2);
                    if (bytes == null || !bytes.SequenceEqual(item.Item3)) return false;
                }
                return true;
            } finally { FreeLibrary(module); }
        }
        public void Apply(string path) {
            IntPtr update = BeginUpdateResource(path, false);
            if (update == IntPtr.Zero) throw new Win32Exception();
            try {
                foreach (var item in entries)
                    if (!UpdateResource(update, (IntPtr)item.Item1, (IntPtr)item.Item2, 0, item.Item3, item.Item3.Length))
                        throw new Win32Exception();
            } catch {
                EndUpdateResource(update, true);
                throw;
            }
            if (!EndUpdateResource(update, false)) throw new Win32Exception();
        }
    }
}
'@
}

$temp = Join-Path $artifacts ('resources-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $temp
$carrier = Join-Path $temp 'coolersync-rust.exe'
$source = Join-Path $temp 'Version.cs'
$manifest = Join-Path $temp 'app.manifest'
$staged = Join-Path $temp 'stage.exe'
$backup = Join-Path $temp 'original.exe'
try {
    $xml = [xml][IO.File]::ReadAllText("$app\app.manifest")
    $identity = $xml.assembly.assemblyIdentity
    $identity.SetAttribute('name', 'CoolerSync.Rust')
    $identity.SetAttribute('version', '0.1.0.0')
    $execution = $xml.assembly.trustInfo.security.requestedPrivileges.requestedExecutionLevel
    if ($execution.level -ne 'requireAdministrator' -or $execution.uiAccess -ne 'false') {
        throw 'Unexpected dashboard execution level.'
    }
    [IO.File]::WriteAllText($manifest, $xml.OuterXml)
    [IO.File]::WriteAllText($source, @'
using System.Reflection;
[assembly: AssemblyTitle("CoolerSync Rust")]
[assembly: AssemblyProduct("CoolerSync Rust")]
[assembly: AssemblyCompany("Wisemind Projects")]
[assembly: AssemblyVersion("0.1.0.0")]
class Resources { static void Main() {} }
'@)
    & $compiler /nologo /target:winexe /platform:x64 "/out:$carrier" "/win32icon:$app\assets\CoolerSync-Icon.ico" "/win32manifest:$manifest" $source
    if ($LASTEXITCODE) { throw 'Could not compile the dashboard resources.' }
    $resources = [CoolerSyncBuild.DashboardResources]::new($carrier, $manifest)
    if (!$resources.Matches($target)) {
        [IO.File]::Copy($target, $staged)
        $resources.Apply($staged)
        if (!$resources.Matches($staged)) { throw 'Rust dashboard resource verification failed.' }
        $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($staged)
        if ($version.ProductName -ne 'CoolerSync Rust' -or $version.FileVersion -ne '0.1.0.0') {
            throw 'Invalid Rust dashboard version information.'
        }
        [IO.File]::Replace($staged, $target, $backup)
    }
    if (!$resources.Matches($target)) { throw 'Failed to install verified Rust dashboard resources.' }
} finally {
    foreach ($file in @($carrier, $source, $manifest, $staged, $backup)) {
        if (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file -Force }
    }
    Remove-Item -LiteralPath $temp
}
