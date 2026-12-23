// SPDX-License-Identifier: MPL-2.0
using System;
using System.Management;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.IO;
[assembly:DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
namespace CoolerSync {
public class Sample {
    public Inventory Hardware=new Inventory();
    public string[] Missing=new string[0];
    public Telemetry T = new Telemetry();
    public int? CpuRpm,SystemRpm;
    public double? Watts;
    public string Status, Frame;
    public DateTime Time;
    public bool Complete { get {return Frame!=null;} }
    public bool Fresh { get {double s=(DateTime.UtcNow-Time).TotalSeconds;return s>=0&&s<=5;} }
}
public partial class WindowsData : IDisposable {
    readonly WindowsCounters counters=new WindowsCounters();
    readonly MonitorTree tree=new MonitorTree();
    readonly Nvidia gpu=new Nvidia();
    string cpuModel,boardModel;
    bool identified;
    bool? pawnRegistered;
    static bool? DetectPawnIO(){
        try{
            using(var key=Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\PawnIO"))
                return key!=null;
        }catch(UnauthorizedAccessException){return null;}
         catch(System.Security.SecurityException){return null;}
         catch(IOException){return null;}
    }
    public static bool Admin {get{return new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator);}}
    static string Property(string table,string key){
        try {
            using(var q=new ManagementObjectSearcher("SELECT "+key+" FROM "+table))
            using(var rows=q.Get())foreach(ManagementObject row in rows)using(row)return Convert.ToString(row[key]).Trim();
        }catch(ManagementException){}catch(UnauthorizedAccessException){}
        return null;
    }
    void Identify(){
        if(identified)return;
        pawnRegistered=DetectPawnIO();
        cpuModel=Property("Win32_Processor","Name");
        boardModel=Property("Win32_BaseBoard","Product");
        identified=true;
    }
    internal const string Origin="CoolerSync / sensors";
    public Sample Sample(string fanKey){return Sample(new Preferences(),fanKey=="system"?1:0);}
    public Sample Sample(Preferences options,int channel){
        var row=counters.Poll();
        return NativeSample(row.Start,row.Cpu,row.Memory,row.Watts,options,channel);
    }
    Sample NativeSample(DateTime start,int? load,int? ram,double? power,Preferences options,int channel){
        var s=new Sample {Time=start};
        var t=s.T;var inv=s.Hardware;
        t.synthetic=false;t.source=Origin;t.capturedUtc=start.ToString("o");
        t.cpuLoadPercent=load;t.memoryLoadPercent=ram;
        if(load.HasValue)inv.Sources["cpuLoadPercent"]="Windows/GetSystemTimes";
        if(ram.HasValue)inv.Sources["memoryLoadPercent"]="Windows/GlobalMemoryStatusEx";
        try{Identify();}catch(Exception e){inv.Warnings.Add(English.Message(e));}
        inv.Processor=cpuModel;inv.Motherboard=boardModel;
        if(!Admin)inv.Warnings.Add("Limited access to low-level sensors.");
        inv.PawnIORegistered=pawnRegistered;
        try{tree.Poll(inv);}catch(Exception e){inv.Warnings.Add("LibreHardwareMonitor / "+English.Message(e));}
        if(inv.NeedsNvml(options.Gpu)){
            try{gpu.Read(inv);}catch(Exception e){if(!String.IsNullOrEmpty(options.Gpu))inv.Warnings.Add("NVML / "+English.Message(e));}
        }
        inv.Select(s,options,channel,power);
        DisplayCatalog.Detect(inv);
        s.Missing=Protocol.Missing(t);
        if(!s.Fresh)s.Status="Reading expired";
        else if(s.Missing.Length>0){
            s.Status="Unavailable: "+string.Join(", ",s.Missing);
            if(pawnRegistered==false&&(!t.cpuTempC.HasValue||!t.boardTempC.HasValue||!t.fanRpm.HasValue||!t.cpuPowerW.HasValue)){
                const string hint="Run setup to add PawnIO for more sensors.";
                inv.Warnings.Add(hint);
                s.Status=hint+"  •  "+s.Status;
            }
        }
        else {s.Frame=Protocol.Hex(Protocol.Encode(t));s.Status="All sensors available";}
        return s;
    }
    public void Dispose(){counters.Dispose();tree.Dispose();gpu.Dispose();}
}
internal static partial class Test {
    sealed class FakePort:ITransport {
        internal int count;
        public void Write(DeviceInfo d,byte[] bytes){count++;}
    }
    static bool Blocked(Telemetry t,DateTime now,DeviceInfo d,bool conflict,bool consent){
        var port=new FakePort();
        try{Safety.Send(t,now,d,conflict,consent,port);}catch(InvalidOperationException){return port.count==0;}
        return false;
    }
    static void Check(bool ok,string desc){if(!ok)throw new Exception(desc);Console.WriteLine("OK  "+desc);}
    internal static void Run(){
        Compatibility();
        PowerCounterTests();
        Check(WindowsData.ConvertPower("RAPL_Package0_PKG",57212)==57.212 && !WindowsData.ConvertPower("_Total",50200).HasValue,"Power source and unit conversion");
        var t=new Telemetry{synthetic=true,cpuTempC=51,gpuTempC=42,cpuLoadPercent=66,memoryLoadPercent=48,boardTempC=40,gpuLoadPercent=4,fanRpm=1215,cpuPowerW=34};
        Check(Protocol.Hex(Protocol.Encode(t))=="00 33 2A 42 30 28 04 04 BF 00 22","Recorded 11-byte HID test vector");
        bool rejected=false;try{Safety.Validate(t,DateTime.UtcNow,null,false,true);}catch(InvalidOperationException){rejected=true;}
        Check(rejected,"Synthetic sample blocked before transmission");
        var now=DateTime.UtcNow;
        var device=new DeviceInfo{Vid=Protocol.Vid,Pid=Protocol.Pid,InputLength=11,OutputLength=11,UsagePage=1,Path="vid_aa88&pid_8666"};
        t.synthetic=false;t.source="isolated test";t.capturedUtc=now.ToString("o");
        var fake=new FakePort();
        Safety.Send(t,now,device,false,true,fake);
        Check(fake.count==1,"Simulated transport without a physical device");
        Check(Blocked(t,now.AddSeconds(6),device,false,true)&&Blocked(t,now.AddSeconds(-1),device,false,true),"Stale and future readings rejected");
        Check(Blocked(t,now,device,true,true)&&Blocked(t,now,device,false,false),"Conflict or missing consent blocks transmission");
        device.OutputLength=24;
        Check(Blocked(t,now,device,false,true),"Incompatible HID descriptor rejected");
        t.cpuTempC=null;rejected=false;try{Protocol.Encode(t);}catch(ArgumentException){rejected=true;}
        Check(rejected,"Missing temperature blocks transmission");
    }
}
}
