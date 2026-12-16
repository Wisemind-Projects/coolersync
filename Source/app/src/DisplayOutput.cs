// SPDX-License-Identifier: MPL-2.0
using System;
using System.Threading;
using System.IO;
using System.Web.Script.Serialization;
namespace CoolerSync {
internal class DisplayOutput:IDisposable {
    internal const string Signal=@"Local\HuskyDisplay_Stop_AA88_8666";
    EventWaitHandle stop;
    internal int Sent;
    internal DateTime? Last;
    internal bool Active {get{return stop!=null;}}
    string path;
    internal void Begin(Sample s){
        if(Active)return;
        if(!s.Complete || !s.Fresh)throw new IOException("Waiting for valid readings.");
        bool created;
        var candidate=new EventWaitHandle(false,EventResetMode.ManualReset,Signal,out created);
        if(!created){candidate.Dispose();throw new IOException("Another app is already sending updates.");}
        stop=candidate;path=null;
    }
    internal void Send(Sample s){
        if(!Active)return;
        if(stop.WaitOne(0)){Dispose();return;}
        if(!s.Fresh || !s.Complete)return;
        if(s.T.source!=WindowsData.Origin||s.T.synthetic!=false||Protocol.Hex(Protocol.Encode(s.T))!=s.Frame)throw new IOException("Could not validate the reading.");
        var devices=NativeHid.Inspect();
        string conflict=Safety.LegacyConflict();
        string state=DisplayCatalog.State(devices,conflict);
        if(state!="Compatible")throw new IOException(DisplayCatalog.Hint(state));
        var d=devices[0];
        if(path!=null&&path!=d.Path)throw new IOException("The HID interface changed.");
        if(stop.WaitOne(0)){Dispose();return;}
        Safety.Send(s.T,DateTime.UtcNow,d,conflict!=null,true,new HidTransport());
        path=d.Path;Sent++;Last=DateTime.Now;
    }
    public void Dispose(){if(stop!=null)stop.Dispose();stop=null;path=null;}
}
}
