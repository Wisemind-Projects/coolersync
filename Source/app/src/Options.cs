// SPDX-License-Identifier: MPL-2.0
using System;
using System.Drawing;
using System.Linq;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Windows.Forms;
using System.Web.Script.Serialization;
namespace CoolerSync {
internal partial class Dashboard {
    Preferences prefs=new Preferences();
    bool configuring;
    ActionKey options,export,startup,resolve;
    bool prompted;
    static readonly Color attention=Art.C(0xffd580);
    int pending=-1;
    bool NeedsChoice(int k){
        if(last==null||last.Complete)return false;
        var t=last.T;
        var sensors=Hardware.Sensors;
        switch(k){
            case 0:return (!t.gpuTempC.HasValue||!t.gpuLoadPercent.HasValue)&&
                sensors.Any(r=>r.Kind=="gpu"&&r.Value.HasValue&&r.Device!=Hardware.VideoId&&
                    sensors.Any(load=>load.Kind=="load"&&load.Device==r.Device&&load.Value.HasValue));
            case 1:return !t.cpuTempC.HasValue&&sensors.Any(r=>r.Kind=="cpu"&&r.Value.HasValue);
            case 2:return !t.boardTempC.HasValue&&sensors.Any(r=>r.Kind=="board"&&r.Value.HasValue);
            case 3:return !t.fanRpm.HasValue&&sensors.Any(r=>r.Kind=="fan"&&r.Value.HasValue);
            default:return false;
        }
    }
    string Guidance(){
        if(pending==2){
            if(Hardware.BoardSelection=="saved-unavailable")return "Saved board sensor unavailable. Choose another source.";
            return "Match the board temperature to System in your BIOS or board utility.";
        }
        if(pending==1)return "Choose a source for CPU temperature.";
        if(pending==3)return "Choose a fan or pump with an RPM reading.";
        return "Choose a graphics card with temperature and usage readings.";
    }
    void ResolveChoice(){
        int k=pending;
        if(k<0)return;
        ShowOptions(true);
        selectors[k].Focus();
        OpenChoices(k);
    }
    void UpdateGuidance(){
        pending=NeedsChoice(2)?2:NeedsChoice(1)?1:NeedsChoice(3)?3:NeedsChoice(0)?0:-1;
        resolve.Visible=pending>=0;
        if(pending<0)return;
        resolve.AccessibleName=UIStrings.Get("Choose source")+" — "+UIStrings.Get(fields[pending]);
        resolve.AccessibleDescription=UIStrings.Get(Guidance());
        if(live&&!Visible&&!prompted&&tray!=null&&tray.Visible){
            prompted=true;
            tray.ShowBalloonTip(5000,resolve.AccessibleName,resolve.AccessibleDescription,ToolTipIcon.Info);
        }
    }
    readonly ActionKey[] selectors=new ActionKey[6];
    readonly string[] fields={"Graphics card","CPU temperature source","Motherboard temperature","Fan or pump","Polling interval","Send at launch"};
    int revision;
    readonly SelectorMenu choices=new SelectorMenu();
    Inventory Hardware {get{return last==null?null:last.Hardware;}}
    void SetupOptions(){
        options=Key("Settings",()=>ShowOptions(!configuring),(g,h)=>{
            if(configuring||h)Art.Box(g,0,0,options.Width,32,6,configuring?Art.Raised:Art.Hover);
            int x=Compact?18:17;
            if(configuring){
                Art.Line(g,x-7,16,x+7,16,accent,1.5f);
                Art.Line(g,x-7,16,x-1,10,accent,1.5f);Art.Line(g,x-7,16,x-1,22,accent,1.5f);
            }else{
                using(var p=new Pen(dim,1.35f)){
                    g.DrawEllipse(p,x-6,10,12,12);g.DrawEllipse(p,x-2,14,4,4);
                    for(int i=0;i<8;i++){
                        double angle=Math.PI*i/4;
                        float dx=(float)Math.Cos(angle),dy=(float)Math.Sin(angle);
                        Art.Line(g,x+6*dx,16+6*dy,x+8*dx,16+8*dy,dim,2);
                    }
                }
            }
            if(!Compact)T(g,configuring?"Dashboard":"Settings",34,0,options.Width-36,32,13,configuring?accent:dim);
        },"Settings");
        resolve=Key("Choose source",ResolveChoice,(g,h)=>{
            int w=resolve.Width;
            Art.Box(g,0,0,w,36,8,h?Art.Hover:Art.Selected,accent);
            T(g,"Choose source",1,0,w-23,36,Narrow?12:13,accent,false,1);
            Art.Line(g,w-24,13,w-19,18,accent,1.5f);Art.Line(g,w-19,18,w-24,23,accent,1.5f);
        },"Choose source");
        resolve.Visible=false;
        for(int i=0;i<6;i++){
            int k=i;
            var b=Key(fields[k],()=>OpenChoices(k),(g,h)=>{
                bool open=choices.IsOpen(selectors[k]);
                int w=selectors[k].Width,height=selectors[k].Height;
                Art.Box(g,0,0,w,height,8,h||open?Art.Hover:Art.Raised,NeedsChoice(k)?attention:h||open?accent:border);
                string value=Current(k);
                const string separator="  ·  ";
                if(Compact&&value.Contains(separator))value=value.Substring(value.IndexOf(separator,StringComparison.Ordinal)+separator.Length);
                T(g,value,Compact?9:14,0,w-(Compact?38:52),height,Compact?12:14,ink);
                Chevron(g,w-22,height/2,open,NeedsChoice(k)?attention:dim);
            },fields[k]);
            b.AccessibleRole=AccessibleRole.ButtonDropDown;
            b.KeyDown+=delegate(object sender,KeyEventArgs e){
                if(e.KeyCode==Keys.Down||e.KeyCode==Keys.F4){e.SuppressKeyPress=true;OpenChoices(k);}
            };
            b.BackColor=panel;b.Visible=false;selectors[k]=b;
        }
        export=SmallButton("Export report",Export);
        startup=SmallButton("Windows startup apps",delegate{
            if(!live)return;
            try{Process.Start(new ProcessStartInfo("ms-settings:startupapps"){UseShellExecute=true});}
            catch{MessageBox.Show(this,UIStrings.Get("Open Startup in Windows Settings."),"CoolerSync");}
        });
    }
    ActionKey SmallButton(string caption,Action click){
        ActionKey b=null;
        b=Key(caption,click,(g,h)=>{
            Art.Box(g,0,0,b.Width,b.Height,8,h?Art.Hover:Art.Raised,h?muted:Art.Track);
            T(g,caption,0,0,b.Width,b.Height,Narrow?12:14,ink,false,1);
        },caption);
        b.BackColor=panel;b.Visible=false;return b;
    }
    void ShowOptions(bool show){
        configuring=show;expanded=false;
        foreach(var b in selectors)b.Visible=show;
        export.Visible=startup.Visible=show;
        UpdateUI();
    }
    string Current(int k){
        if(k==4)return (prefs.Interval/1000.0).ToString("0.#",UIStrings.Format)+" s";
        if(k==5)return prefs.AutoSend==null?"Installer default":prefs.AutoSend.Value?"Enabled":"Disabled";
        string id=new[]{prefs.Gpu,prefs.Cpu,prefs.Board,prefs.Fan}[k];
        var hw=Hardware;
        if(NeedsChoice(k))return String.IsNullOrEmpty(id)?"Choose source":"Saved source unavailable";
        if(hw==null)return String.IsNullOrEmpty(id)?"Automatic":"Unavailable";
        string source=null;
        if(k==0)source=hw.VideoId;
        else hw.Sources.TryGetValue(new[]{"","cpuTempC","boardTempC","fanA"}[k],out source);
        if(!String.IsNullOrEmpty(id))source=id;
        var r=hw.Sensors.FirstOrDefault(item=>k==0?item.Device==source:item.Id==source);
        string value=r==null?(k==0?hw.Graphics:null):k==0?r.Model:r.Name;
        if(String.IsNullOrEmpty(value))value=UIStrings.Get("Unavailable");
        return String.IsNullOrEmpty(id)?UIStrings.Get("Automatic")+"  ·  "+value:value;
    }
    void Choice(string label,bool selected,Action<Preferences> apply){
        var item=new ToolStripMenuItem(label,null,delegate{
            var next=prefs.Copy();
            apply(next);ApplyOptions(next);
        }){Checked=selected,Padding=Padding.Empty,ToolTipText=label};
        choices.Items.Add(item);
    }
    void OpenChoices(int k){
        if(!choices.BeginToggle(selectors[k]))return;
        while(choices.Items.Count>0)choices.Items[0].Dispose();
        if(k==4){
            foreach(int ms in Preferences.Intervals)
                Choice((ms/1000.0).ToString("0.#",UIStrings.Format)+" s",prefs.Interval==ms,p=>p.Interval=ms);
        }else if(k==5){
            Choice(UIStrings.Get("Installer default"),prefs.AutoSend==null,p=>p.AutoSend=null);
            Choice(UIStrings.Get("Enabled"),prefs.AutoSend==true,p=>p.AutoSend=true);
            Choice(UIStrings.Get("Disabled"),prefs.AutoSend==false,p=>p.AutoSend=false);
        }else{
            string selected=new[]{prefs.Gpu,prefs.Cpu,prefs.Board,prefs.Fan}[k];
            Action<Preferences,string> set=(p,id)=>{
                if(k==0)p.Gpu=id;
                if(k==1)p.Cpu=id;
                if(k==2)p.Board=id;
                if(k==3){p.Fan=id;p.Channel=0;}
            };
            Choice(UIStrings.Get("Automatic"),String.IsNullOrEmpty(selected),p=>set(p,""));
            var keys=new HashSet<string>();
            if(Hardware!=null)foreach(var r in Hardware.Sensors){
                if(k==0 ? r.Kind!="gpu"&&r.Kind!="load" : r.Kind!=new[]{"","cpu","board","fan"}[k])continue;
                string key=k==0?r.Device:r.Id;
                if(!keys.Add(key))continue;
                string label=k==0?r.Model+"  ·  "+r.Device:r.Name+"  ·  "+(r.Value.HasValue?r.Value.Value.ToString("0",UIStrings.Format)+(k==3?" RPM":" °C"):"—")+"  ·  "+r.Device;
                Choice(label,selected==key,p=>set(p,key));
                if(k!=0&&!r.Value.HasValue)choices.Items[choices.Items.Count-1].Enabled=false;
            }
        }
        choices.ShowFor(selectors[k],36,4);
        foreach(ToolStripMenuItem item in choices.Items)if(item.Checked&&item.Enabled){item.Select();break;}
    }
    void ApplyOptions(Preferences next){
        bool changed=prefs.Gpu!=next.Gpu||prefs.Cpu!=next.Cpu||prefs.Board!=next.Board||prefs.Fan!=next.Fan||channel!=next.Channel;
        prefs=next;timer.Interval=prefs.Interval;channel=prefs.Channel;
        if(live)try{prefs.Save();}catch{MessageBox.Show(this,UIStrings.Get("Preferences could not be saved."),"CoolerSync");}
        if(changed){
            revision++;ready=tries=0;last=null;history.Clear();problem="";
            if(output.Active||requested){output.Dispose();requested=false;autoStart=true;}
        }
        UpdateUI();if(live&&changed)Tick();
    }
    void PaintOptions(Graphics g){
        Card(g,content);
        int left=content.Left+Inset,right=content.Right-Inset,h=Short?36:Dense?46:64;
        T(g,"Sensor settings",left,content.Top,Compact?content.Width-2*Inset:content.Width/2,h,Dense?19:22,ink);
        if(!Compact)T(g,pending>=0?"Review highlighted sources":"Changes apply immediately",right-content.Width/2,content.Top,content.Width/2,h,Dense?12:13,pending>=0?attention:dim,false,2);
        for(int k=0;k<6;k++){
            bool warn=NeedsChoice(k);
            var b=selectors[k];
            int top=b.Top-(Dense?20:26);
            T(g,fields[k],b.Left,top,b.Width,20,Dense?12:14,warn?attention:dim);
            if(warn&&!Compact)T(g,"Selection needed",b.Right-134,top,134,20,Dense?11:12,attention,false,2);
        }
        Art.Line(g,left,export.Top-(Dense?8:12),right,export.Top-(Dense?8:12),border);
        if(last!=null){
            string text=(8-last.Missing.Length)+"/8";
            if(!Compact)text+=" "+UIStrings.Get("readings")+"   •   "+UIStrings.Get(last.Hardware.DisplayState??"Preview");
            T(g,text,startup.Right+8,export.Top,right-startup.Right-8,export.Height,Narrow?11:13,pending>=0?attention:muted,false,2);
        }
    }
    internal static string Report(Sample s,string sendingError=null){
        if(s==null)return "{}";
        var h=s.Hardware;
        var home=Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        return new JavaScriptSerializer().Serialize(new{
            app="CoolerSync 1.0.0-beta.1",time=s.Time.ToString("o"),fresh=s.Fresh,
            cpu=h.Processor,gpu=h.Graphics,board=h.Motherboard,display=h.Display,
            compatible=h.Compatible,displayState=h.DisplayState,hid=h.DisplayCandidates,legacyConflict=h.Conflict,
            sendingError=String.IsNullOrEmpty(sendingError)?null:String.IsNullOrEmpty(home)?sendingError:sendingError.Replace(home,"%USERPROFILE%"),
            boardSelection=h.BoardSelection,pawnIORegistered=h.PawnIORegistered,missing=s.Missing,readings=s.T,sources=h.Sources,
            sensors=h.Sensors,warnings=h.Warnings.Select(x=>String.IsNullOrEmpty(home)?x:x.Replace(home,"%USERPROFILE%")).ToArray()
        });
    }
    void Export(){
        var snapshot=last;
        if(!live||snapshot==null)return;
        using(var dialog=new SaveFileDialog{Filter="JSON (*.json)|*.json",FileName="CoolerSync-report.json",DefaultExt="json",AddExtension=true}){
            if(dialog.ShowDialog(this)!=DialogResult.OK)return;
            try{File.WriteAllText(dialog.FileName,Report(last??snapshot,problem));}
            catch(Exception e){MessageBox.Show(this,English.Message(e),"CoolerSync");}
        }
    }
}
}
