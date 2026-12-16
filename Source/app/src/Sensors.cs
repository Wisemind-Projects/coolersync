// SPDX-License-Identifier: MPL-2.0
using System;
using System.Linq;
using System.Collections.Generic;
using System.Web.Script.Serialization;
using Microsoft.Win32;
using LibreHardwareMonitor.Hardware;

namespace CoolerSync {
public sealed class Preferences {
    public string Gpu="", Cpu="", Fan="", Board="";
    public int Interval=1200, Channel;
    public bool? AutoSend;
    internal const string Key=@"HKEY_CURRENT_USER\Software\CoolerSync";
    internal static readonly int[] Intervals={1000,1200,2000,3000};
    // Only the retired provider's identifiers revert to auto. A missing
    // manually selected device must still remain missing.
    internal void MigrateSources(){
        if((Cpu??"").StartsWith("direct/",StringComparison.Ordinal))Cpu="";
        if((Board??"").StartsWith("direct/",StringComparison.Ordinal))Board="";
        if((Fan??"").StartsWith("direct/",StringComparison.Ordinal))Fan="";
    }
    internal static Preferences Load(){
        try {
            var p=new JavaScriptSerializer().Deserialize<Preferences>((string)Registry.GetValue(Key,"Options","{}"));
            if(p!=null && Intervals.Contains(p.Interval) && (p.Channel==0||p.Channel==1)){
                p.MigrateSources();
                return p;
            }
        }catch{}
        return new Preferences();
    }
    internal Preferences Copy(){return (Preferences)MemberwiseClone();}
    internal void Save(){
        Registry.SetValue(Key,"Options",new JavaScriptSerializer().Serialize(this),RegistryValueKind.String);
    }
}

public sealed class Reading {
    public string Kind, Id, Name, Device, Model;
    public double? Value;
    internal Reading(string kind,string id,string name,double? value,string device,string model){
        Kind=kind;Id=id;Name=name;Value=value;Device=device;Model=model;
    }
}
public sealed class Inventory {
    public string Processor, Motherboard, Graphics, VideoId, FanA, FanB, Display, DisplayState;
    public bool Compatible;
    public string BoardSelection, Conflict;
    public List<HidSummary> DisplayCandidates=new List<HidSummary>();
    public bool? PawnIORegistered;
    public List<Reading> Sensors=new List<Reading>();
    public List<string> Warnings=new List<string>();
    public Dictionary<string,string> Sources=new Dictionary<string,string>();
    internal void Add(string kind,string id,string name,double? value,string device,string model){
        if(value.HasValue){
            double v=value.Value;
            bool valid=!(Double.IsInfinity(v)||Double.IsNaN(v));
            if(kind=="power")valid&=v>0 && v<=1000;
            else if(kind=="load")valid&=v>=0 && v<=100;
            else if(kind=="fan")valid&=v>0 && v<30000;
            else valid&=v>0 && v<=150;
            if(!valid)value=null;
        }
        Sensors.Add(new Reading(kind,id,name,value,device,model));
    }
    static readonly string[] gpuTemperatures={"GPU Core","GPU Temperature","Core","GPU","GPU Edge","GPU Core Temperature"};
    static readonly string[] gpuLoads={"GPU Core","D3D 3D","GPU 3D","GPU Utilization","GPU Total","GPU","3D"};
    static int Rank(string name,string[] labels){
        string s=name.Trim().ToLowerInvariant();
        for(int i=0;i<labels.Length;i++)if(String.Equals(s,labels[i],StringComparison.OrdinalIgnoreCase))return i;
        return 1000;
    }
    Reading Pick(string kind,string id,string device,params string[] labels){
        var items=Sensors.Where(r=>r.Kind==kind&&(device==null||r.Device==device));
        // A saved selection never falls through to a different device.
        if(!String.IsNullOrEmpty(id))return items.FirstOrDefault(r=>r.Id==id);
        return items.Where(r=>r.Value.HasValue && Rank(r.Name,labels)<1000)
            .OrderBy(r=>Rank(r.Name,labels)).FirstOrDefault();
    }
    int? Use(string key,Reading r){
        if(r==null)return null;
        Sources[key]=r.Id;
        return r.Value.HasValue?(int?)Math.Round(r.Value.Value):null;
    }
    static string FanName(Reading fan,string fallback){
        return fan==null?fallback:fan.Name.Replace("CPU Fan","CPU").Replace("System Fan","System").Replace("Chassis Fan","Chassis").Trim();
    }
    Reading CpuTemperature(Preferences p){
        return Pick("cpu",p.Cpu,null,"CPU Package","Core (Tctl/Tdie)","Core (Tdie)","CPU (Tctl/Tdie)","Core (Tctl)","CPU Cores","Core Max","CPU Core","CPU","Package");
    }
    Reading BoardTemperature(Preferences p){
        if(!String.IsNullOrEmpty(p.Board)){
            var selected=Pick("board",p.Board,null);
            BoardSelection=selected!=null&&selected.Value.HasValue?"manual":"saved-unavailable";
            return selected;
        }
        // A chip's channel number, order or temperature alone cannot identify a board sensor.
        var candidates=Sensors.Where(r=>r.Kind=="board"&&r.Value.HasValue).ToList();
        string[] labels={"Motherboard","Mainboard","System","Board","SYSTIN","System 1","System #1",
            "Motherboard Temperature","System Temperature","Mainboard Temperature","Board Temperature",
            "System Temp","Motherboard Temp","Mainboard Temp","Board Temp","MB Temp","MB Temperature","MB"};
        var named=candidates.Select(r=>new {Reading=r,Rank=Rank((r.Name??"").Replace('_',' ').Replace('-',' '),labels)})
            .Where(item=>item.Rank<1000).OrderBy(item=>item.Rank).ToList();
        if(named.Count>0&&(named.Count==1||named[0].Rank!=named[1].Rank)){
            BoardSelection="automatic";
            return named[0].Reading;
        }
        BoardSelection=candidates.Count==0?"unavailable":"choice-required";
        return null;
    }
    internal bool NeedsNvml(string selected){
        if(!String.IsNullOrEmpty(selected))return selected.StartsWith("nvml/",StringComparison.Ordinal);
        // Vendor APIs in the hardware tree may only expose one of the two readings.
        return !Sensors.Any(r=>r.Kind=="gpu"&&r.Value.HasValue&&Rank(r.Name,gpuTemperatures)<1000
            && Pick("load",null,r.Device,gpuLoads)!=null);
    }
    internal void Select(Sample s,Preferences p,int channel,double? rapl){
        var t=s.T;
        var cpu=CpuTemperature(p);
        t.cpuTempC=Use("cpuTempC",cpu);
        // The Windows counter refers only to socket 0. Do not mix it with a second CPU.
        bool native=rapl>0 && rapl<=1000 && (cpu==null?String.IsNullOrEmpty(p.Cpu):cpu.Device.EndsWith("/0",StringComparison.Ordinal));
        var watts=native?null:Pick("power",null,cpu==null?null:cpu.Device,"CPU Package","CPU Package Power","Package","Package Power","CPU PPT");
        s.Watts=native?rapl:watts==null?null:watts.Value;
        if(s.Watts.HasValue){
            Sources["cpuPowerW"]=watts==null?"Windows/RAPL_Package0_PKG":watts.Id;
            t.cpuPowerW=(int)Math.Truncate(s.Watts.Value);
        }
        var gpus=Sensors.Where(r=>r.Kind=="gpu"||r.Kind=="load").GroupBy(r=>r.Device);
        var gpu=String.IsNullOrEmpty(p.Gpu)?
            gpus.OrderByDescending(g=>g.Any(r=>r.Kind=="gpu"&&r.Value.HasValue&&Rank(r.Name,gpuTemperatures)<1000))
                .ThenByDescending(g=>g.Any(r=>r.Kind=="load"&&r.Value.HasValue&&Rank(r.Name,gpuLoads)<1000))
                .ThenBy(g=>g.Key.StartsWith("/gpu-intel",StringComparison.OrdinalIgnoreCase)).FirstOrDefault()
            :gpus.FirstOrDefault(g=>g.Key==p.Gpu);
        if(gpu!=null){
            Graphics=gpu.First().Model;VideoId=gpu.Key;
            t.gpuTempC=Use("gpuTempC",Pick("gpu",null,VideoId,gpuTemperatures));
            t.gpuLoadPercent=Use("gpuLoadPercent",Pick("load",null,VideoId,gpuLoads));
        }
        t.boardTempC=Use("boardTempC",BoardTemperature(p));
        var fans=Sensors.Where(r=>r.Kind=="fan").ToList();
        var first=String.IsNullOrEmpty(p.Fan)?fans.Where(r=>r.Value.HasValue)
            .OrderBy(r=>Rank(r.Name,new[]{"cpu fan","cpu","cpu fan #1","cpu fan 1","cpu_fan","aio pump","pump fan","pump"})).FirstOrDefault()
            :fans.FirstOrDefault(r=>r.Id==p.Fan);
        var second=fans.Where(r=>r!=first&&r.Value.HasValue)
            .OrderBy(r=>Rank(r.Name,new[]{"system fan 1","system #1","system 1","chassis fan #1","chassis #1"})).FirstOrDefault();
        FanA=FanName(first,"—");FanB=FanName(second,"—");
        s.CpuRpm=Use("fanA",first);s.SystemRpm=Use("fanB",second);
        t.fanRpm=channel==0?s.CpuRpm:s.SystemRpm;
        if(Sources.ContainsKey(channel==0?"fanA":"fanB"))Sources["fanRpm"]=Sources[channel==0?"fanA":"fanB"];
    }
}

// Keep the hardware tree private to one polling worker. Copy scalar values
// into a new inventory each time, so the UI never reads a live driver object.
internal sealed class MonitorTree:IDisposable {
    Computer pc;
    bool started;
    string failure;
    internal void Poll(Inventory inv){
        if(!started){
            started=true;
            pc=new Computer{IsCpuEnabled=true,IsGpuEnabled=true,IsMotherboardEnabled=true};
            try{pc.Open();}
            catch(Exception e){failure=e.GetType().Name+": "+English.Message(e);}
        }
        if(failure!=null)inv.Warnings.Add(failure);
        if(pc==null)return;
        foreach(IHardware hw in pc.Hardware)Visit(hw,inv);
    }
    static void Visit(IHardware h,Inventory inv){
        try{
            h.Update();
            string model=h.Name, device=h.Identifier.ToString();
            bool cpu=h.HardwareType==HardwareType.Cpu;
            bool video=h.HardwareType==HardwareType.GpuNvidia||h.HardwareType==HardwareType.GpuAmd||h.HardwareType==HardwareType.GpuIntel;
            bool board=h.HardwareType==HardwareType.Motherboard||h.HardwareType==HardwareType.SuperIO||h.HardwareType==HardwareType.EmbeddedController;
            if(cpu && String.IsNullOrEmpty(inv.Processor))inv.Processor=model;
            if(h.HardwareType==HardwareType.Motherboard && String.IsNullOrEmpty(inv.Motherboard))inv.Motherboard=model;
            foreach(ISensor r in h.Sensors){
                string kind=null;
                if(r.SensorType==SensorType.Temperature)kind=cpu?"cpu":video?"gpu":board?"board":null;
                if(cpu && r.SensorType==SensorType.Power)kind="power";
                if(board && r.SensorType==SensorType.Fan)kind="fan";
                if(video && r.SensorType==SensorType.Load)kind="load";
                if(kind=="cpu" && r.Name.IndexOf("Distance",StringComparison.OrdinalIgnoreCase)>=0)continue;
                if(kind!=null)inv.Add(kind,r.Identifier.ToString(),r.Name,r.Value,device,model);
            }
        }catch(Exception e){inv.Warnings.Add(h.Name+" / "+English.Message(e));}
        foreach(IHardware child in h.SubHardware)Visit(child,inv);
    }
    public void Dispose(){if(pc!=null)try{pc.Close();}catch{}}
}
}
