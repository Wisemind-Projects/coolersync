// SPDX-License-Identifier: MPL-2.0
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using Microsoft.Win32.SafeHandles;

namespace CoolerSync {
public sealed class Telemetry {
    public bool? synthetic { get; set; }
    public string source { get; set; }
    public string capturedUtc { get; set; }
    public int? cpuTempC { get; set; }
    public int? gpuTempC { get; set; }
    public int? cpuLoadPercent { get; set; }
    public int? memoryLoadPercent { get; set; }
    public int? boardTempC { get; set; }
    public int? gpuLoadPercent { get; set; }
    public int? fanRpm { get; set; }
    public int? cpuPowerW { get; set; }
    public static Telemetry Parse(string json) {
        if (json.Length > 65536) throw new ArgumentException("JSON exceeds 64 KiB.");
        var serializer=new JavaScriptSerializer();
        var raw=serializer.DeserializeObject(json) as Dictionary<string,object>;
        if(raw==null)throw new ArgumentException("The JSON root must be an object.");
        string[] numbers={"cpuTempC","gpuTempC","cpuLoadPercent","memoryLoadPercent","boardTempC","gpuLoadPercent","fanRpm","cpuPowerW"};
        foreach(var pair in raw){
            bool numeric=Array.IndexOf(numbers,pair.Key)>=0;
            if(!numeric&&pair.Key!="synthetic"&&pair.Key!="source"&&pair.Key!="capturedUtc")throw new ArgumentException("Unknown field: "+pair.Key);
            if(pair.Value==null)continue;
            if(numeric&&!(pair.Value is int)&&!(pair.Value is long))throw new ArgumentException("Expected an integer field: "+pair.Key);
            if(pair.Key=="synthetic"&&!(pair.Value is bool))throw new ArgumentException("synthetic must be a Boolean.");
            if((pair.Key=="source"||pair.Key=="capturedUtc")&&!(pair.Value is string))throw new ArgumentException("Expected a text field: "+pair.Key);
        }
        return serializer.Deserialize<Telemetry>(json);
    }
    public static Telemetry Load(string path) {
        if (new FileInfo(path).Length > 65536) throw new ArgumentException("File exceeds 64 KiB.");
        return Parse(File.ReadAllText(path));
    }
}
public static class Protocol {
    public const int Vid = 0xAA88, Pid = 0x8666, ReportLength = 11;
    public static string[] Missing(Telemetry t){
        var names=new[]{"CPU °C","GPU °C","CPU %","RAM %","MB °C","GPU %","RPM","CPU W"};
        var fields=new[]{t.cpuTempC,t.gpuTempC,t.cpuLoadPercent,t.memoryLoadPercent,t.boardTempC,t.gpuLoadPercent,t.fanRpm,t.cpuPowerW};
        var missing=new List<string>();
        for(int i=0;i<fields.Length;i++)if(!fields[i].HasValue)missing.Add(names[i]);
        return missing.ToArray();
    }
    static int Value(int? n, int max, string name) {
        if (!n.HasValue) throw new ArgumentException("Sensor unavailable: " + name);
        if (n.Value < 0 || n.Value > max) throw new ArgumentException("Out of range: " + name);
        return n.Value;
    }
    public static byte[] Encode(Telemetry t) {
        if (t == null) throw new ArgumentException("Missing sensor data.");
        var b = new byte[ReportLength];
        b[1] = (byte)Value(t.cpuTempC, 255, "CPU °C");
        b[2] = (byte)Value(t.gpuTempC, 255, "GPU °C");
        b[3] = (byte)Value(t.cpuLoadPercent, 100, "CPU %");
        b[4] = (byte)Value(t.memoryLoadPercent, 100, "RAM %");
        b[5] = (byte)Value(t.boardTempC, 255, "motherboard °C");
        b[6] = (byte)Value(t.gpuLoadPercent, 100, "GPU %");
        int fan = Value(t.fanRpm, 65535, "RPM"), power = Value(t.cpuPowerW, 65535, "CPU W");
        b[7] = (byte)(fan >> 8); b[8] = (byte)(fan & 255);
        b[9] = (byte)(power >> 8); b[10] = (byte)(power & 255);
        return b;
    }
    public static string Hex(byte[] b) { return BitConverter.ToString(b).Replace('-', ' '); }
}
}
