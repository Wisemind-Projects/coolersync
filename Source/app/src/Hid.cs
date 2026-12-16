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
public sealed class DeviceInfo {
    public string Path; public int Vid, Pid, InputLength, OutputLength, FeatureLength;
    public int UsagePage, Usage, Version; public string Error;
    public override string ToString() {
        return string.Format("{0:X4}:{1:X4} output={2} input={3} feature={4} usage={5:X4}:{6:X4}\r\n{7}{8}",
            Vid, Pid, OutputLength, InputLength, FeatureLength, UsagePage, Usage, Path,
            Error == null ? "" : "\r\nMetadata unavailable: " + Error);
    }
}
// Export only protocol metadata. Device paths can contain serial numbers.
public sealed class HidSummary {
    public string Vendor, Product, Version, Error;
    public int? InputBytes, OutputBytes, FeatureBytes, UsagePage, Usage;
    internal HidSummary(DeviceInfo d){
        Error=d.Error;
        if(d.Vid!=0||d.Pid!=0){
            Vendor=d.Vid.ToString("X4");Product=d.Pid.ToString("X4");Version=d.Version.ToString("X4");
        }
        if(Error==null){
            InputBytes=d.InputLength;OutputBytes=d.OutputLength;FeatureBytes=d.FeatureLength;
            UsagePage=d.UsagePage;Usage=d.Usage;
        }
    }
}
public interface ITransport { void Write(DeviceInfo d, byte[] report); }
internal sealed class DisplayProfile {
    internal readonly string Label,Token;
    readonly int vid,pid,size;
    internal DisplayProfile(int vendor,int product,int length){
        vid=vendor;pid=product;size=length;
        Token=String.Format("vid_{0:x4}&pid_{1:x4}",vid,pid);
        Label=String.Format("USB HID    {0:X4}:{1:X4}    /    {2} bytes",vid,pid,size);
    }
    internal bool Match(DeviceInfo d){
        return d!=null && d.Error==null && d.Vid==vid && d.Pid==pid &&
            d.InputLength==size && d.OutputLength==size && d.FeatureLength==0 &&
            d.UsagePage==1 && d.Usage==0 && !String.IsNullOrEmpty(d.Path) &&
            d.Path.IndexOf(Token,StringComparison.OrdinalIgnoreCase)>=0;
    }
}
internal static class DisplayCatalog {
    // Only devices with the validated full 11-byte protocol belong in this table.
    static readonly DisplayProfile[] profiles={new DisplayProfile(Protocol.Vid,Protocol.Pid,Protocol.ReportLength)};
    internal static bool Candidate(string path){
        return !String.IsNullOrEmpty(path)&&Array.Exists(profiles,p=>path.IndexOf(p.Token,StringComparison.OrdinalIgnoreCase)>=0);
    }
    internal static DisplayProfile Find(DeviceInfo d){return Array.Find(profiles,p=>p.Match(d));}
    internal static string State(List<DeviceInfo> all,string conflict){
        if(all.Count==0)return "No supported display";
        if(all.Count>1)return "Multiple displays";
        var d=all[0];
        if(conflict!=null)return conflict;
        if(d.Error=="Win32 32"||d.Error=="Win32 33")return "Display busy";
        if(d.Error=="Win32 5")return "Access denied";
        if(d.Error!=null)return "HID read failed";
        return Find(d)==null?"Incompatible HID":"Compatible";
    }
    internal static string Hint(string state){
        switch(state){
            case "Legacy app active":case "Legacy service active":case "Display busy":
                return "Close the old cooler app. If you removed it, restart Windows.";
            case "Conflict check failed":return "Could not check the old cooler service. Restart Windows and try again.";
            case "Access denied":return "Windows denied USB access. Close other cooler apps and check permissions.";
            case "HID read failed":return "Cannot read USB details. Restart Windows. If this persists, export a report.";
            case "Incompatible HID":return "Unexpected USB format. Export a report from Settings to check compatibility.";
            default:return state;
        }
    }
    internal static void Describe(Inventory inv,List<DeviceInfo> all,string conflict){
        inv.DisplayCandidates=all.ConvertAll(d=>new HidSummary(d));
        inv.Conflict=conflict;
        inv.DisplayState=State(all,conflict);
        inv.Compatible=inv.DisplayState=="Compatible";
        inv.Display=inv.Compatible?Find(all[0]).Label:inv.DisplayState;
    }
    internal static void Detect(Inventory inv){
        try{
            var all=NativeHid.Inspect();
            Describe(inv,all,all.Count==1?Safety.LegacyConflict():null);
        }catch(Exception e){inv.Display=inv.DisplayState="Display unavailable";inv.Warnings.Add(English.Message(e));}
    }
}
public static class Safety {
    public static void Validate(Telemetry t, DateTime now, DeviceInfo d, bool conflict, bool consent) {
        Protocol.Encode(t);
        if (!consent) throw new InvalidOperationException("Allow display updates before sending.");
        if (t.synthetic != false) throw new InvalidOperationException("Synthetic reading or unspecified source.");
        if (string.IsNullOrWhiteSpace(t.source)) throw new InvalidOperationException("Missing sensor source.");
        DateTimeOffset stamp;
        if (t.capturedUtc == null || !t.capturedUtc.EndsWith("Z", StringComparison.Ordinal) ||
            !DateTimeOffset.TryParse(t.capturedUtc, CultureInfo.InvariantCulture, DateTimeStyles.None, out stamp))
            throw new InvalidOperationException("capturedUtc must be an ISO UTC timestamp ending in Z.");
        double age = (now.ToUniversalTime() - stamp.UtcDateTime).TotalSeconds;
        if (age < 0 || age > 5) throw new InvalidOperationException("Sensor data is over 5 seconds old or dated in the future.");
        if (conflict) throw new InvalidOperationException("Update blocked. The original app or service is running or its status is unavailable.");
        if (DisplayCatalog.Find(d)==null)
            throw new InvalidOperationException("Could not verify the HID device or report size.");
    }
    public static void Send(Telemetry t, DateTime now, DeviceInfo d, bool conflict, bool consent, ITransport port) {
        Validate(t, now, d, conflict, consent); port.Write(d, Protocol.Encode(t));
    }
    static readonly HashSet<string> legacyNames=new HashSet<string>(StringComparer.OrdinalIgnoreCase){
        "CPU COOLER V3.0","CPU Server","SendTemp","HuskyWatercooler"
    };
    internal static string LegacyConflict(){
        try{
            var processes=Process.GetProcesses();
            try{
                foreach(var process in processes){
                    string name;
                    try{name=process.ProcessName;}
                    catch(InvalidOperationException){continue;} // Process ended during enumeration.
                    if(legacyNames.Contains(name))return "Legacy app active";
                }
            }finally{foreach(var process in processes)process.Dispose();}
            var services=System.ServiceProcess.ServiceController.GetServices();
            try{
                foreach(var s in services)
                    if(string.Equals(s.ServiceName,"tifSer",StringComparison.OrdinalIgnoreCase)
                       && s.Status!=System.ServiceProcess.ServiceControllerStatus.Stopped)return "Legacy service active";
                return null;
            }finally{foreach(var s in services)s.Dispose();}
        }catch{return "Conflict check failed";}
    }
}
public static class NativeHid {
    [StructLayout(LayoutKind.Sequential)] struct InterfaceData { public int cbSize; public Guid guid; public int flags; public IntPtr reserved; }
    [StructLayout(LayoutKind.Sequential)] struct Attributes { public int Size; public ushort VendorID, ProductID, Version; }
    [StructLayout(LayoutKind.Sequential)] struct Caps {
        public ushort Usage, UsagePage, Input, Output, Feature;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst=17)] public ushort[] Reserved;
        public ushort LinkNodes, InputButtons, InputValues, InputIndices, OutputButtons, OutputValues, OutputIndices, FeatureButtons, FeatureValues, FeatureIndices;
    }
    [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid g);
    [DllImport("setupapi.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr SetupDiGetClassDevs(ref Guid g, IntPtr e, IntPtr h, int f);
    [DllImport("setupapi.dll", SetLastError=true)] static extern bool SetupDiEnumDeviceInterfaces(IntPtr h, IntPtr d, ref Guid g, int i, ref InterfaceData data);
    [DllImport("setupapi.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr h, ref InterfaceData data, IntPtr detail, int size, out int required, IntPtr dev);
    [DllImport("setupapi.dll")] static extern bool SetupDiDestroyDeviceInfoList(IntPtr h);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] internal static extern SafeFileHandle CreateFile(string p, uint access, uint share, IntPtr security, uint disposition, uint flags, IntPtr template);
    [DllImport("hid.dll", SetLastError=true)] static extern bool HidD_GetAttributes(SafeFileHandle h, ref Attributes a);
    [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(SafeFileHandle h, out IntPtr p);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr p);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr p, out Caps c);
    public static List<DeviceInfo> Inspect() {
        var found = new List<DeviceInfo>(); Guid g; HidD_GetHidGuid(out g);
        IntPtr set = SetupDiGetClassDevs(ref g, IntPtr.Zero, IntPtr.Zero, 0x12);
        if (set == new IntPtr(-1)) throw new System.ComponentModel.Win32Exception();
        try {
            for (int i=0; ;i++) {
                var data = new InterfaceData(); data.cbSize=Marshal.SizeOf(data);
                if (!SetupDiEnumDeviceInterfaces(set, IntPtr.Zero, ref g, i, ref data)) {
                    int err=Marshal.GetLastWin32Error(); if (err != 259) throw new System.ComponentModel.Win32Exception(err); break;
                }
                int size; SetupDiGetDeviceInterfaceDetail(set, ref data, IntPtr.Zero, 0, out size, IntPtr.Zero);
                if (size < 8) continue;
                IntPtr buf=Marshal.AllocHGlobal(size);
                try {
                    Marshal.WriteInt32(buf, IntPtr.Size==8 ? 8 : 6);
                    if (!SetupDiGetDeviceInterfaceDetail(set, ref data, buf, size, out size, IntPtr.Zero)) continue;
                    string path=Marshal.PtrToStringUni(IntPtr.Add(buf, 4));
                    if (!DisplayCatalog.Candidate(path)) continue;
                    var d=new DeviceInfo {Path=path}; found.Add(d);
                    // Desired access ZERO: metadata only; no ReadFile, output report or feature request.
                    using (var h=CreateFile(path, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero)) {
                        if (h.IsInvalid) { d.Error="Win32 " + Marshal.GetLastWin32Error(); continue; }
                        var a=new Attributes(); a.Size=Marshal.SizeOf(a);
                        if (!HidD_GetAttributes(h, ref a)) { d.Error="Attributes unavailable"; continue; }
                        d.Vid=a.VendorID; d.Pid=a.ProductID; d.Version=a.Version;
                        IntPtr prep;
                        if (!HidD_GetPreparsedData(h, out prep)) { d.Error="Descriptor unavailable"; continue; }
                        try {
                            Caps c; if (HidP_GetCaps(prep, out c) != 0x110000) {d.Error="HidP_GetCaps failed"; continue;}
                            d.InputLength=c.Input; d.OutputLength=c.Output; d.FeatureLength=c.Feature; d.Usage=c.Usage; d.UsagePage=c.UsagePage;
                        } finally { HidD_FreePreparsedData(prep); }
                    }
                } finally { Marshal.FreeHGlobal(buf); }
            }
        } finally { SetupDiDestroyDeviceInfoList(set); }
        return found;
    }
}
public sealed class HidTransport : ITransport {
    [DllImport("kernel32.dll",SetLastError=true)]
    static extern bool WriteFile(SafeFileHandle handle, byte[] report, int length, out int written, IntPtr overlapped);
    public void Write(DeviceInfo d, byte[] b) {
        if (b.Length!=11 || b[0]!=0) throw new InvalidOperationException("Invalid report.");
        // Exclusive handle. No feature commands, reads or retry loops.
        using (var h=NativeHid.CreateFile(d.Path, 0x40000000, 0, IntPtr.Zero, 3, 0, IntPtr.Zero)) {
            if (h.IsInvalid) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
            int written;
            if(!WriteFile(h,b,b.Length,out written,IntPtr.Zero))throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
            if(written!=b.Length)throw new IOException("Unexpected byte count: "+written);
            Console.WriteLine("WriteFile OK. Bytes accepted by Windows = "+written+" at "+DateTime.Now.ToString("o"));
        }
    }
}
}
