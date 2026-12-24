// SPDX-License-Identifier: MPL-2.0
// Read only. Keep LibreHardwareMonitor and its .NET runtime outside the Rust
// process. Source selection, preferences, packet creation and USB live in Rust.
using System;
using System.Collections.Generic;
using System.IO;
using System.Management;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Web.Script.Serialization;
using LibreHardwareMonitor.Hardware;
using Microsoft.Win32;

[assembly:DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
namespace CoolerSync {
internal sealed class SensorHost : IDisposable {
    readonly Computer computer;
    readonly string processor, motherboard, failure;
    readonly bool? pawn;
    readonly bool limited;

    // Resolve static metadata only once. The tree can still be read without WMI.
    static string Property(string table, string key) {
        try {
            using (var query = new ManagementObjectSearcher("SELECT " + key + " FROM " + table)) {
                query.Options.Timeout = TimeSpan.FromSeconds(1);
                using (var rows = query.Get())
                    foreach (ManagementObject row in rows)
                        using (row) return Convert.ToString(row[key]).Trim();
            }
        } catch (Exception) {}
        return "";
    }

    SensorHost() {
        processor = Property("Win32_Processor", "Name");
        motherboard = Property("Win32_BaseBoard", "Product");
        using (var identity = WindowsIdentity.GetCurrent())
            limited = !new WindowsPrincipal(identity).IsInRole(WindowsBuiltInRole.Administrator);
        try {
            using (var key = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\PawnIO"))
                pawn = key != null;
        } catch (Exception) {}
        try {
            computer = new Computer { IsCpuEnabled = true, IsGpuEnabled = true, IsMotherboardEnabled = true };
            computer.Open();
        } catch (Exception e) {
            failure = "LibreHardwareMonitor / " + English.Message(e);
        }
    }

    sealed class Inventory {
        public string Processor, Motherboard;
        public bool? PawnIORegistered;
        public readonly List<object> Sensors = new List<object>();
        public readonly List<string> Warnings = new List<string>();
    }

    static string Kind(HardwareType hardware, SensorType type, string name) {
        switch (hardware) {
            case HardwareType.Cpu:
                if (type == SensorType.Temperature && name.IndexOf("Distance", StringComparison.OrdinalIgnoreCase) < 0)
                    return "cpu";
                if (type == SensorType.Power) return "power";
                break;
            case HardwareType.GpuNvidia:
            case HardwareType.GpuAmd:
            case HardwareType.GpuIntel:
                if (type == SensorType.Temperature) return "gpu";
                if (type == SensorType.Load) return "load";
                break;
            case HardwareType.Motherboard:
            case HardwareType.SuperIO:
            case HardwareType.EmbeddedController:
                if (type == SensorType.Temperature) return "board";
                if (type == SensorType.Fan) return "fan";
                break;
        }
        return null;
    }

    static void Visit(IHardware hardware, Inventory inventory) {
        string model = hardware.Name ?? "";
        try {
            hardware.Update();
            var device = hardware.Identifier.ToString();
            if (hardware.HardwareType == HardwareType.Cpu && inventory.Processor.Length == 0)
                inventory.Processor = model;
            if (hardware.HardwareType == HardwareType.Motherboard && model.Length != 0)
                inventory.Motherboard = model;
            foreach (var sensor in hardware.Sensors) {
                string name = sensor.Name ?? "";
                string kind = Kind(hardware.HardwareType, sensor.SensorType, name);
                if (kind == null) continue;
                double? value = sensor.Value;
                if (value.HasValue && (double.IsNaN(value.Value) || double.IsInfinity(value.Value))) value = null;
                inventory.Sensors.Add(new {
                    Kind = kind, Id = sensor.Identifier.ToString(), Name = name,
                    Value = value, Device = device, Model = model
                });
            }
        } catch (Exception e) {
            inventory.Warnings.Add(model + " / " + English.Message(e));
        }
        foreach (var child in hardware.SubHardware) Visit(child, inventory);
    }

    object Poll(long sequence, bool needPower) {
        var inventory = new Inventory { Processor = processor, Motherboard = motherboard, PawnIORegistered = pawn };
        if (limited) inventory.Warnings.Add("Limited access to low-level sensors.");
        if (failure != null) inventory.Warnings.Add(failure);
        double? watts = null;
        if (needPower) {
            try { watts = WindowsData.ReadPower(); }
            catch (Exception e) { inventory.Warnings.Add("Windows power / " + English.Message(e)); }
        }
        try {
            if (computer != null) foreach (var node in computer.Hardware) Visit(node, inventory);
        } catch (Exception e) {
            inventory.Warnings.Add("LibreHardwareMonitor / " + English.Message(e));
        }
        return new { sequence, inventory, watts };
    }

    public void Dispose() {
        if (computer != null) try { computer.Close(); } catch (Exception) {}
    }

    [DllImport("kernel32.dll")] static extern uint SetErrorMode(uint mode);
    static int Main(string[] args) {
        SetErrorMode(0x8003); // Suppress system error dialogs in the hidden child.
        SensorHost host = null;
        try {
            if (args.Length != 1 || args[0] != "--pipe" || !Console.IsInputRedirected || !Console.IsOutputRedirected)
                return 2;
            English.Use();
            var json = new JavaScriptSerializer();
            using (var input = Console.OpenStandardInput())
            using (var output = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false))) {
                Console.SetOut(TextWriter.Null); // Library logging must not enter the private protocol.
                output.AutoFlush = true;
                long sequence = 0;
                for (;;) {
                    // JSON integer + LF. No paths, register numbers or write operations are accepted.
                    int op = input.ReadByte();
                    if (op == -1) return 0; // parent closed stdin
                    if (op < '0' || op > '2' || input.ReadByte() != '\n') return 2;
                    sequence++;
                    if (op == '0') {
                        // Check assembly loading without opening the computer or polling sensors.
                        output.WriteLine(json.Serialize(new { sequence, library = typeof(Computer).Assembly.GetName().Name }));
                    } else {
                        if (host == null) host = new SensorHost();
                        output.WriteLine(json.Serialize(host.Poll(sequence, op == '2')));
                    }
                }
            }
        } catch (Exception) { return 1; }
        finally { if (host != null) host.Dispose(); }
    }
}
}
