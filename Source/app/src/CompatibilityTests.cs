// SPDX-License-Identifier: MPL-2.0
using System;
using System.IO;
using System.Drawing;
using System.Collections.Generic;
using System.Web.Script.Serialization;

namespace CoolerSync {
internal static partial class Test {
    internal static Inventory Simulated(){
        var h=new Inventory { Processor="AMD Ryzen",Motherboard="Test board" };
        h.Add("cpu","die","Core (Tctl/Tdie)",61,"/amdcpu/0","Ryzen");
        h.Add("cpu","other","CCD1 (Tdie)",52,"/amdcpu/0","Ryzen");
        h.Add("power","watts","Package",67.6,"/amdcpu/0","Ryzen");
        h.Add("gpu","igpu","GPU Core",51,"/gpu-intel/0","Intel");
        h.Add("load","usage1","D3D 3D",17,"/gpu-intel/0","Intel");
        h.Add("gpu","hotspot","GPU Hot Spot",88,"/gpu-amd/0","Radeon");
        h.Add("gpu","dgpu","GPU Core",55,"/gpu-amd/0","Radeon");
        h.Add("load","usage2","GPU Core",49,"/gpu-amd/0","Radeon");
        h.Add("board","vrm","VRM",69,"/board","Model");
        h.Add("board","system","System",38,"/board","Model");
        h.Add("fan","pump","AIO Pump",2300,"/board","Model");
        h.Add("fan","cpu","CPU Fan",950,"/board","Model");
        return h;
    }
    static Sample Simulate(Inventory h,Preferences p){
        var s=new Sample{Hardware=h,Time=DateTime.UtcNow};
        s.T.cpuLoadPercent=11;s.T.memoryLoadPercent=48;s.T.synthetic=true;
        h.Select(s,p,p.Channel,null);s.Missing=Protocol.Missing(s.T);
        return s;
    }
    internal static Sample Unlabeled(Preferences preferences){
        var h=Simulated();
        h.Sensors.RemoveAll(r=>r.Kind=="board");
        int[] readings={36,41,44,0,49,36};
        for(int i=0;i<readings.Length;i++){
            if(readings[i]==0)continue;
            h.Add("board","board/temperature/"+i,"Temperature #"+(i+1),readings[i],"/board","Test controller");
        }
        h.Compatible=true;h.Display=h.DisplayState="Compatible";
        var s=Simulate(h,preferences);
        if(s.Missing.Length==0)s.Frame=Protocol.Hex(Protocol.Encode(s.T));
        s.Status=s.Complete?"All sensors available":"Unavailable: MB °C";
        return s;
    }
    static void GuidedSelection(){
        var p=new Preferences();
        var s=Unlabeled(p);
        Check(s.Missing.Length==1&&s.Missing[0]=="MB °C"&&s.Hardware.BoardSelection=="choice-required"&&!s.Complete,
            "Numbered temperatures require a choice, never guess by index or value");
        var js=new JavaScriptSerializer();
        p.Board="board/temperature/4";
        s=Unlabeled(js.Deserialize<Preferences>(js.Serialize(p)));
        Check(s.Complete&&s.T.boardTempC==49&&s.Hardware.BoardSelection=="manual"&&s.Hardware.Sources["boardTempC"]==p.Board,
            "Manual source survives settings round trip and restores the eighth reading");
        p.Board="board/temperature/3";
        s=Unlabeled(p);
        Check(!s.Complete&&s.Hardware.BoardSelection=="saved-unavailable","Missing saved channel never silently changes");
        var h=Unlabeled(new Preferences()).Hardware;
        h.Add("board","mb","MB_TEMP",37,"/board","Test controller");
        Check(Simulate(h,new Preferences()).T.boardTempC==37,"Explicit board alias recognized among numbered channels");
        h.Add("board","mb2","MB Temp",42,"/other","Test controller");
        Check(!Simulate(h,new Preferences()).T.boardTempC.HasValue,"Duplicate labels request manual selection");
        var d=new DeviceInfo{Path="vid_aa88&pid_8666#private-serial",Vid=Protocol.Vid,Pid=Protocol.Pid,InputLength=11,OutputLength=11,UsagePage=1};
        var devices=new System.Collections.Generic.List<DeviceInfo>{d};
        DisplayCatalog.Describe(h,devices,"Legacy service active");
        Check(!h.Compatible&&h.DisplayState=="Legacy service active","Active legacy service takes precedence");
        d.Error="Win32 32";Check(DisplayCatalog.State(devices,null)=="Display busy","Busy USB device");
        d.Error="Win32 5";Check(DisplayCatalog.State(devices,null)=="Access denied","USB permission failure");
        d.Error="Descriptor unavailable";Check(DisplayCatalog.State(devices,null)=="HID read failed","Missing descriptor is not a protocol mismatch");
        d.Error=null;d.Usage=9;
        DisplayCatalog.Describe(h,devices,null);
        var report=Dashboard.Report(new Sample{Hardware=h});
        Check(!h.Compatible&&report.Contains("Incompatible HID")&&report.Contains("AA88")&&report.Contains("OutputBytes")&&!report.Contains("private-serial"),"HID mismatch reported without device path");
        d.Usage=0;
        Check(DisplayCatalog.State(devices,null)=="Compatible","Conflict cleared and descriptor verified");
        devices.Add(d);Check(DisplayCatalog.State(devices,null)=="Multiple displays","Multiple interfaces rejected");
        devices.Clear();Check(DisplayCatalog.State(devices,null)=="No supported display","Absent display");
    }
    static void ChartFill(){
        foreach(bool large in new[]{false,true}){
            foreach(int height in new[]{24,160,480,1180}){
                using(var image=new Bitmap(40,height+20))
                using(var g=Graphics.FromImage(image)){
                    g.Clear(Color.Black);
                    var line=new List<PointF>{new PointF(2,10),new PointF(38,10)};
                    Dashboard.Stroke(g,line,8,height+8,large);
                    int first=image.GetPixel(20,13).B,previous=first;
                    for(int y=14;y<height+8;y++){
                        int blue=image.GetPixel(20,y).B;
                        if(blue>previous+1)throw new Exception("Repeated chart fill at height "+height+" row "+y);
                        previous=blue;
                    }
                    if(first<30||previous>10)throw new Exception("Chart fill does not fade to its baseline");
                }
            }
        }
        Check(true,"Single gradient from chart top to baseline at compact and portrait heights");
    }
    static void Compatibility(){
        ChartFill();
        GuidedSelection();
        var s=Simulate(Simulated(),new Preferences());
        Check(s.Missing.Length==0&&s.T.cpuTempC==61&&s.T.cpuPowerW==67&&s.T.boardTempC==38&&s.T.fanRpm==950,"Ryzen package and labeled motherboard sensors");
        Check(s.T.gpuTempC==55&&s.T.gpuLoadPercent==49&&s.Hardware.Graphics=="Radeon","Discrete GPU and core temperature over hotspot");
        s=Simulate(Simulated(),new Preferences{Gpu="/gpu-intel/0",Cpu="other",Fan="pump",Board="vrm"});
        Check(s.T.gpuTempC==51&&s.T.gpuLoadPercent==17&&s.T.cpuTempC==52&&s.T.fanRpm==2300&&s.T.boardTempC==69,"Explicit iGPU, alternate CPU and board sensors, pump");
        s=Simulate(Simulated(),new Preferences{Gpu="gone",Fan="gone"});
        Check(!s.T.gpuTempC.HasValue&&!s.T.gpuLoadPercent.HasValue&&!s.T.fanRpm.HasValue&&s.T.cpuTempC==61&&s.Missing.Length==3,"Unavailable saved devices remain missing");
        var saved=new Preferences{Cpu="direct/cpu",Board="direct/system",Fan="direct/cpufan",Gpu="/gpu-intel/0",Interval=2000,AutoSend=false};
        saved.MigrateSources();
        s=Simulate(Simulated(),saved);
        Check(s.Missing.Length==0&&s.T.cpuTempC==61&&s.T.fanRpm==950&&s.T.boardTempC==38&&
            s.T.gpuTempC==51&&saved.Interval==2000&&saved.AutoSend==false,"Retired sources migrate to automatic discovery without resetting preferences");
        saved=new Preferences{Cpu="other",Board="vrm",Fan="gone"};
        saved.MigrateSources();
        Check(saved.Cpu=="other"&&saved.Board=="vrm"&&saved.Fan=="gone","Keep generic manual sensor selections");
        var inv=Simulated();
        inv.Sensors.RemoveAll(r=>r.Kind=="power"||r.Kind=="fan"||r.Kind=="board");
        inv.Add("board","x","System",Double.NaN,"/board","Model");
        inv.Add("fan","y","CPU Fan",-1,"/board","Model");
        inv.Add("power","z","Package",Double.PositiveInfinity,"/amdcpu/0","Ryzen");
        s=Simulate(inv,new Preferences());
        Check(s.Missing.Length==3&&s.T.cpuTempC==61&&s.T.gpuTempC==55,"Malformed optional sensors do not suppress remaining readings");
        bool blocked=false;
        try{Protocol.Encode(s.T);}catch(ArgumentException){blocked=true;}
        Check(blocked,"Partial readings cannot be substituted with zero in a real frame");
        var js=new JavaScriptSerializer();
        var report=Dashboard.Report(s);
        Check(js.DeserializeObject(report)!=null&&report.Contains("RPM")&&!report.Contains("DevicePath"),"Local compatibility report");
        inv=new Inventory();
        inv.Add("cpu","first","CPU Package",44,"/intelcpu/0","Core");
        inv.Add("cpu","second","CPU Package",53,"/intelcpu/1","Core");
        inv.Add("power","power1","CPU Package",41,"/intelcpu/0","Core");
        inv.Add("power","power2","CPU Package",65,"/intelcpu/1","Core");
        inv.Add("gpu","gpu","GPU Core",37,"/gpu-nvidia/0","GeForce");
        inv.Add("load","usage","GPU Core",0,"/gpu-nvidia/0","GeForce");
        s=Simulate(inv,new Preferences{Cpu="second"});
        Check(s.T.cpuTempC==53&&s.T.cpuPowerW==65&&s.T.gpuLoadPercent==0,"CPU and power share the same device, zero GPU load retained");
        var second=new Sample();
        inv.Select(second,new Preferences{Cpu="second"},0,29.7);
        Check(second.T.cpuPowerW==65,"Windows package zero never supplies another CPU");
        var first=new Sample();
        inv.Select(first,new Preferences(),0,29.7);
        Check(first.T.cpuPowerW==29&&inv.Sources["cpuPowerW"]=="Windows/RAPL_Package0_PKG","Windows power takes priority on socket zero");
        Check(!inv.NeedsNvml("")&&inv.NeedsNvml("nvml/0")&&inv.NeedsNvml("nvml/1"),"Keep complete GPU pairs and explicit NVML selections");
        inv.Sensors.RemoveAll(r=>r.Kind=="load"||r.Kind=="cpu"||r.Kind=="power");
        Check(inv.NeedsNvml("")&&!inv.NeedsNvml("/gpu-nvidia/0"),"Incomplete GPU pairs allow automatic fallback only");
        inv.Add("load","usage","GPU Core",0,"/gpu-nvidia/0","GeForce");
        var limited=new Sample();
        limited.T.cpuLoadPercent=30;limited.T.memoryLoadPercent=40;
        inv.Select(limited,new Preferences(),0,29.7);
        Check(Protocol.Missing(limited.T).Length==3&&limited.T.cpuPowerW==29&&limited.T.gpuLoadPercent==0&&
            !limited.T.cpuTempC.HasValue&&!limited.T.boardTempC.HasValue&&!limited.T.fanRpm.HasValue,
            "Partial mode retains native and GPU data without inventing low-level readings");
        var d=new DeviceInfo {Vid=Protocol.Vid,Pid=0x1234,InputLength=11,OutputLength=11,UsagePage=1,Path="vid_aa88&pid_1234"};
        Check(DisplayCatalog.Find(d)==null&&!DisplayCatalog.Candidate(d.Path),"Unknown display rejected even at the same report length");
        Check(Protocol.Missing(new Telemetry()).Length==8,"All eight missing fields reported");
    }
    sealed class Recorded {public Telemetry T{get;set;} public string Frame{get;set;}}
    internal static void Replay(string path){
        var original=new JavaScriptSerializer().Deserialize<Recorded>(File.ReadAllText(path));
        var t=original.T;
        t.synthetic=true;
        Check(Protocol.Hex(Protocol.Encode(t))==original.Frame,"Read-only replay of a v2 frame");
    }
}
}
