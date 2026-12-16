// SPDX-License-Identifier: MPL-2.0
using System;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using System.Web.Script.Serialization;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Timer=System.Windows.Forms.Timer;
namespace CoolerSync {
internal partial class Dashboard:Form {
    readonly WindowsData reader=new WindowsData();
    readonly DisplayOutput output=new DisplayOutput();
    readonly Timer timer=new Timer{Interval=1200},watch=new Timer{Interval=400};
    readonly List<Sample> history=new List<Sample>();
    readonly ToolTip tips=new ToolTip{InitialDelay=450,ReshowDelay=120,AutoPopDelay=7000};
    readonly NotifyIcon tray;
    readonly ContextMenuStrip menu;
    readonly ToolStripMenuItem sendItem;
    readonly ActionKey send,details,fanA,fanB,hideKey,mini;
    readonly ActionKey language;
    readonly SelectorMenu languages;
    readonly ToolStripMenuItem english,portuguese;
    readonly Dictionary<ActionKey,string[]> captions=new Dictionary<ActionKey,string[]>();
    readonly bool live;
    readonly EventWaitHandle restore;
    bool busy,closing,requested,autoStart,quitting,expanded,notified,stale;
    int ready,tries,channel;
    string problem="";
    Sample last;
    internal static string DirectoryPath=AppDomain.CurrentDomain.BaseDirectory;
    bool OnAir {get{return requested||autoStart||output.Active;}}
    bool CanStart {get{return last!=null&&last.Complete&&last.Fresh&&(!live||last.Hardware.Compatible);}}
    bool Sending {get{return output.Active&&output.Last.HasValue&&CanStart;}}
    internal string Status {
        get{
            if(closing)return "Dashboard closed";
            if(problem.Length>0)return problem;
            if(stale)return "Reading expired";
            if(last==null)return "Reading sensors…";
            if(!last.Hardware.Compatible&&live)return last.Hardware.DisplayState;
            if(pending>=0)return "Selection needed";
            if(autoStart)return "Checking readings…";
            if(!last.Complete)return OnAir?"Waiting for readings":"Partial";
            if(!OnAir)return "Updates off";
            if(Sending)return UIStrings.Count(output.Sent);
            return "Starting updates…";
        }
    }
    ActionKey Key(string name,Action click,Action<Graphics,bool> paint,string hint){
        var key=new ActionKey(name,click){Render=paint};
        Controls.Add(key);captions[key]=new[]{name,hint};return key;
    }
    internal void SetLanguage(bool pt){
        bool saved=UIStrings.Set(pt,live);
        ApplyLanguage();
        if(live)Log(last);
        if(!saved)MessageBox.Show(this,UIStrings.Get("Language changed for this session only. Windows could not save your preference."),"CoolerSync",MessageBoxButtons.OK,MessageBoxIcon.Information);
    }
    internal Dashboard(bool startSending,bool run,EventWaitHandle signal=null,bool testing=false,bool systemFan=false){
        live=run;autoStart=startSending;restore=signal;
        if(live)prefs=Preferences.Load();
        if(systemFan)prefs.Channel=1;
        timer.Interval=prefs.Interval;channel=prefs.Channel;
        AutoScaleMode=AutoScaleMode.None;FormBorderStyle=FormBorderStyle.None;
        MaximizeBox=true;StartPosition=FormStartPosition.CenterScreen;BackColor=Art.Bg;ForeColor=Art.Ink;
        Text="CoolerSync";ClientSize=new Size(DefaultWidth,DefaultHeight);DoubleBuffered=true;Icon=Art.Large;
        KeyPreview=true;AccessibleName="CoolerSync sensor dashboard";
        languages=new SelectorMenu();
        english=LanguageOption("English",false);
        portuguese=LanguageOption("Português",true);
        language=Key("Language",OpenLanguages,LanguageKey,"Language");
        language.AccessibleRole=AccessibleRole.ButtonDropDown;
        language.KeyDown+=delegate(object owner,KeyEventArgs e){
            if(e.KeyCode==Keys.Down||e.KeyCode==Keys.F4){e.SuppressKeyPress=true;OpenLanguages();}
        };
        languages.Closed+=delegate{language.Invalidate();};
        SetupOptions();
        mini=Key("Minimize",()=>WindowState=FormWindowState.Minimized,(g,over)=>CaptionButton(g,0,over),"Minimize");
        hideKey=Key("Minimize to system tray",()=>Close(),(g,over)=>CaptionButton(g,2,over),"Keep running in the system tray");
        fanA=Key("Select CPU fan speed",()=>Choose(0),(g,over)=>FanKey(g,over,0),"Show the CPU header speed without changing it.");
        fanB=Key("Select System 1 fan speed",()=>Choose(1),(g,over)=>FanKey(g,over,1),"Show the System 1 header speed without changing it.");
        fanA.BackColor=fanB.BackColor=Art.Surface;
        send=Key("Start sending",Toggle,SendKey,null);send.BackColor=Art.Surface;
        details=Key("Technical details",()=>{if(configuring)ShowOptions(false);expanded=!expanded;UpdateUI();},DetailsKey,"Show or hide device details");
        SetupLayout();
        if(live||testing){
            menu=new ContextMenuStrip{ShowImageMargin=false,AutoSize=false,Size=new Size(192,129),Padding=new Padding(4),BackColor=Art.Surface,ForeColor=Art.Ink,Renderer=new TrayRenderer()};
            menu.Items.Add("Open dashboard",null,delegate{Reveal();});
            sendItem=new ToolStripMenuItem("Start sending",null,delegate{Toggle();});
            menu.Items.Add(sendItem);menu.Items.Add(new ToolStripSeparator());menu.Items.Add("Exit CoolerSync",null,delegate{Quit();});
            foreach(ToolStripItem item in menu.Items){
                item.AutoSize=false;
                item.Size=new Size(192,item is ToolStripSeparator?10:37);
                item.Padding=Padding.Empty;
            }
            tray=new NotifyIcon{Icon=Art.Small,Text="CoolerSync",ContextMenuStrip=menu};
            tray.MouseClick+=delegate(object sender,MouseEventArgs e){if(e.Button==MouseButtons.Left)Reveal();};
            tray.BalloonTipClicked+=delegate{Reveal();if(pending>=0)ResolveChoice();};
            if(!testing)tray.Visible=true;
        }
        timer.Tick+=delegate{Tick();};
        watch.Tick+=delegate{
            if(restore!=null&&restore.WaitOne(0))Reveal();
            if(last!=null&&!last.Fresh){stale=true;last=null;ready=0;UpdateUI();if(live)Log(null);}
        };
        if(live)Shown+=delegate{timer.Start();watch.Start();Tick();};
        KeyDown+=delegate(object sender,KeyEventArgs e){if(e.KeyCode==Keys.Escape&&(expanded||configuring)){ShowOptions(false);e.Handled=true;}};
        ApplyLanguage();
    }
    ToolStripMenuItem LanguageOption(string name,bool pt){
        var option=new ToolStripMenuItem(name,null,delegate{SetLanguage(pt);}) {
            AutoSize=false,Size=new Size(160,37),Padding=Padding.Empty,AccessibleName=name
        };
        languages.Items.Add(option);
        return option;
    }
    void OpenLanguages(){
        if(!languages.BeginToggle(language))return;
        languages.ShowFor(language,37,5,132);
        (UIStrings.Portuguese?portuguese:english).Select();
        language.Invalidate();
    }
    void ApplyLanguage(){
        AccessibleName=UIStrings.Get("CoolerSync sensor dashboard");
        foreach(var item in captions){
            item.Key.Text=item.Key.AccessibleName=UIStrings.Get(item.Value[0]);
            if(item.Value[1]!=null)tips.SetToolTip(item.Key,UIStrings.Get(item.Value[1]));
        }
        UpdateZoom();
        english.Checked=!UIStrings.Portuguese;
        portuguese.Checked=UIStrings.Portuguese;
        language.Text=UIStrings.Portuguese?"Português":"English";
        language.AccessibleName=UIStrings.Get("Language")+", "+language.Text;
        language.Invalidate();
        if(menu!=null){
            menu.Items[0].Text=UIStrings.Get("Open dashboard");
            menu.Items[3].Text=UIStrings.Get("Exit CoolerSync");
        }
        UpdateUI();
    }
    void Choose(int value){
        if(channel==value)return;
        var next=prefs.Copy();
        next.Channel=value;ApplyOptions(next);
    }
    void Toggle(){
        if(OnAir){requested=autoStart=false;output.Dispose();problem="";UpdateUI();if(live)Log(last);}
        else if(CanStart&&live){problem="";requested=true;UpdateUI();Tick();}
    }
    void Recollect(){
        if(tray==null)return;
        Hide();ShowInTaskbar=false;
        if(!notified&&live){
            notified=true;
            tray.ShowBalloonTip(2800,"CoolerSync",UIStrings.Get("Monitoring continues in the system tray. Click to open or right-click to exit."),ToolTipIcon.Info);
        }
        if(live)Log(last);
    }
    internal void Reveal(){
        if(closing)return;
        if(!ShowInTaskbar)ShowInTaskbar=true;if(!Visible)Show();
        if(WindowState==FormWindowState.Minimized)WindowState=FormWindowState.Normal;Activate();BringToFront();Invalidate();
    }
    internal void Quit(){quitting=true;Close();}
    protected override void OnFormClosing(FormClosingEventArgs e){
        if(!quitting&&e.CloseReason==CloseReason.UserClosing&&tray!=null){
            e.Cancel=true;Recollect();base.OnFormClosing(e);return;
        }
        closing=quitting=true;requested=autoStart=false;timer.Stop();watch.Stop();output.Dispose();
        if(tray!=null)tray.Visible=false;
        if(live)Log(null);
        if(busy&&e.CloseReason==CloseReason.UserClosing)e.Cancel=true;
        base.OnFormClosing(e);
    }
    protected override void Dispose(bool disposing){
        if(disposing&&!IsDisposed){
            if(tray!=null){tray.Visible=false;tray.Dispose();}
            choices.Dispose();languages.Dispose();if(menu!=null)menu.Dispose();tips.Dispose();timer.Dispose();watch.Dispose();output.Dispose();
            if(!busy)reader.Dispose();
        }base.Dispose(disposing);
    }
    void UpdateUI(){
        UpdateGuidance();
        export.Enabled=last!=null;
        options.Text=options.AccessibleName=UIStrings.Get(configuring?"Dashboard":"Settings");
        if(tips.GetToolTip(options)!=options.Text)tips.SetToolTip(options,options.Text);
        if(configuring)for(int i=0;i<6;i++){
            string title=UIStrings.Get(fields[i])+" · "+UIStrings.Get(Current(i));
            selectors[i].AccessibleName=title;
            if(tips.GetToolTip(selectors[i])!=title)tips.SetToolTip(selectors[i],title);
        }
        if(Hardware!=null){
            fanA.AccessibleName=Hardware.FanA??"—";fanB.AccessibleName=Hardware.FanB??"—";
            tips.SetToolTip(fanA,fanA.AccessibleName);tips.SetToolTip(fanB,fanB.AccessibleName);
        }
        fanA.Enabled=last==null||last.CpuRpm.HasValue;
        fanB.Enabled=last==null||last.SystemRpm.HasValue;
        send.Enabled=OnAir||CanStart;send.Text=send.AccessibleName=UIStrings.Get(OnAir?"Stop sending":"Start sending");
        details.Text=details.AccessibleName=UIStrings.Get(expanded?"Back to dashboard":"Technical details");
        if(tray!=null){
            sendItem.Text=send.AccessibleName;sendItem.Enabled=send.Enabled;
            string tip="CoolerSync";
            if(last!=null&&last.Fresh&&last.T.cpuTempC.HasValue)tip+="  •  CPU "+last.T.cpuTempC+" °C";
            tip+="  •  "+UIStrings.Get(Sending?"Sending":OnAir?"Waiting":"Updates off");
            if(tray.Text!=tip)tray.Text=tip;
        }
        if(Visible&&WindowState!=FormWindowState.Minimized)Invalidate(true);
    }
    internal void Display(Sample s){
        last=s;stale=false;history.Add(s);
        history.RemoveAll(a=>(s.Time-a.Time).TotalSeconds>60);if(history.Count>120)history.RemoveAt(0);
        UpdateUI();
    }
    void Log(Sample s){
        try{
            string f=Path.Combine(DirectoryPath,"status.json");
            string text=new JavaScriptSerializer().Serialize(new{timestamp=DateTime.Now.ToString("o"),language=UIStrings.Language,updates=output.Sent,active=output.Active,lastSent=output.Last.HasValue?output.Last.Value.ToString("o"):null,status=UIStrings.Get(Status),inTray=!Visible&&!closing,channel=Hardware==null?null:channel==0?Hardware.FanA:Hardware.FanB,sample=s});
            File.WriteAllText(f+".tmp",text);
            if(File.Exists(f))File.Replace(f+".tmp",f,null);else File.Move(f+".tmp",f);
        }catch(IOException){}catch(UnauthorizedAccessException){}
    }
    async void Tick(){
        if(busy||closing||!live)return;busy=true;
        try{
            int selection=channel,version=revision;
            var config=prefs;
            Sample s=await Task.Run(()=>reader.Sample(config,selection));
            if(closing||version!=revision)return;
            Display(s);ready=CanStart?Math.Min(3,ready+1):0;
            if(autoStart){
                if(pending>=0&&s.Hardware.Compatible)tries=0;
                else if(++tries>=25&&ready<3){autoStart=false;problem=s.Hardware.Compatible?(s.Complete?"Waiting for valid readings.":s.Status):DisplayCatalog.Hint(s.Hardware.DisplayState);}
                if(ready>=3){
                    autoStart=false;requested=true;
                }
            }
            if(requested&&output.Active&&!s.Hardware.Compatible)throw new IOException(DisplayCatalog.Hint(s.Hardware.DisplayState));
            if(requested&&ready>0){
                if(!output.Active)output.Begin(s);
                output.Send(s);
                if(!output.Active)requested=false;
            }
            UpdateUI();Log(s);
        }catch(Exception e){
            requested=autoStart=false;problem=English.Message(e);output.Dispose();UpdateUI();Log(last);
            if(!Visible&&tray!=null&&!closing)tray.ShowBalloonTip(4000,UIStrings.Get("Sending stopped"),UIStrings.Get(problem),ToolTipIcon.Warning);
        }
        finally{busy=false;if(closing&&!IsDisposed)Close();}
    }
    internal void ExerciseTray(){
        if(live||tray==null)throw new InvalidOperationException();
        ShowInTaskbar=false;StartPosition=FormStartPosition.Manual;Location=new Point(-26000,-26000);
        ExerciseZoom();Show();
        notified=true;tray.Visible=true;Application.DoEvents();
        // The off-screen test window can lose activation while another app has focus.
        // Keep test popups open until their normal button toggle or an explicit Close.
        choices.AutoClose=languages.AutoClose=false;
        ExerciseLayout();
        if(Icon!=Art.Large||tray.Icon!=Art.Small||Icon.Width<16||tray.Icon.Width<16)throw new Exception("Invalid application icon.");
        if(!tray.Visible||!Visible||send.Enabled)throw new Exception("Incorrect initial state.");
        Close();Application.DoEvents();
        if(Visible||IsDisposed||!tray.Visible||ShowInTaskbar)throw new Exception("Close did not minimize to the tray.");
        menu.Items[0].PerformClick();Application.DoEvents();
        if(!Visible||!ShowInTaskbar||WindowState!=FormWindowState.Normal)throw new Exception("Failed to restore the window.");
        CheckFrame();
        WindowState=FormWindowState.Minimized;Reveal();if(WindowState!=FormWindowState.Normal)throw new Exception("Minimized");
        Display(Test.Unlabeled(prefs));
        if(!resolve.Visible||pending!=2||send.Enabled)throw new Exception("Missing selection prompt");
        resolve.PerformClick();Application.DoEvents();
        if(!configuring||!choices.IsOpen(selectors[2])||choices.Items.Count!=6)throw new Exception("Board shortcut: "+configuring+" / "+choices.Visible+" / "+choices.Items.Count+" / "+ClientSize);
        choices.Items[4].PerformClick();choices.Close();
        if(last!=null||prefs.Board!="board/temperature/4")throw new Exception("Board selection");
        Display(Test.Unlabeled(prefs));
        if(resolve.Visible||!send.Enabled||last.T.boardTempC!=49)throw new Exception("Board choice did not restore readiness");
        selectors[2].PerformClick();choices.Items[0].PerformClick();choices.Close();
        if(prefs.Board!=""||last!=null)throw new Exception("Reset board to automatic");
        Console.WriteLine("OK  Guided board selection, readiness and reset to Automatic.");
        if(!configuring||!selectors[0].Visible)throw new Exception("Settings page");
        foreach(var key in selectors){
            key.PerformClick();Application.DoEvents();
            if(!choices.IsOpen(key)||choices.Width!=key.Width)throw new Exception("Selector "+key.Text+" width "+choices.Width+"/"+key.Width+" open "+choices.Visible+" active "+(ActiveForm==this)+" source "+(choices.SourceControl==key));
            key.PerformClick();Application.DoEvents();
            if(choices.Visible)throw new Exception("Selector did not toggle closed");
        }
        selectors[4].PerformClick();Application.DoEvents();
        if(!choices.Visible||choices.Items.Count!=4)throw new Exception("Interval dropdown");
        choices.Items[2].PerformClick();choices.Close();Application.DoEvents();
        if(timer.Interval!=2000)throw new Exception("Interval update");
        selectors[5].PerformClick();choices.Items[2].PerformClick();choices.Close();
        if(prefs.AutoSend!=false)throw new Exception("Launch preferences");
        Display(new Sample{Hardware=Test.Simulated(),Time=DateTime.UtcNow,Status="Partial"});
        selectors[0].PerformClick();Application.DoEvents();
        if(choices.Items.Count!=3)throw new Exception("GPU list");
        choices.Items[1].PerformClick();choices.Close();
        if(prefs.Gpu!="/gpu-intel/0"||last!=null)throw new Exception("GPU selection invalidates old frame");
        options.PerformClick();Application.DoEvents();
        Console.WriteLine("OK  Settings, polling interval, auto-send, GPU selection and stale frame invalidation.");
        fanB.PerformClick();if(channel!=1)throw new Exception("System 1 channel");
        fanA.PerformClick();if(channel!=0)throw new Exception("CPU channel");
        details.PerformClick();if(!expanded)throw new Exception("Technical details");
        details.PerformClick();if(expanded)throw new Exception("Back to dashboard");
        requested=true;UpdateUI();
        fanB.PerformClick();details.PerformClick();
        language.PerformClick();Application.DoEvents();
        if(!languages.IsOpen(language)||languages.Width!=language.Width)throw new Exception("Language width "+languages.Width+"/"+language.Width+" open "+languages.Visible+" active "+(ActiveForm==this));
        language.PerformClick();Application.DoEvents();
        if(languages.Visible)throw new Exception("Language dropdown did not toggle closed");
        language.PerformClick();Application.DoEvents();
        if(!languages.Visible||!english.Checked||portuguese.Checked)throw new Exception("Language menu failed to open.");
        portuguese.PerformClick();languages.Close();Application.DoEvents();
        if(language.Text!="Português"||!portuguese.Checked||english.Checked)throw new Exception("Incorrect Portuguese selection.");
        if(!UIStrings.Portuguese||!OnAir||!expanded||channel!=1||sendItem.Text!="Parar envio"||menu.Items[0].Text!="Abrir painel"||details.AccessibleName!="Voltar ao painel"||!tray.Text.Contains("Aguardando")||UIStrings.Count(2)!="2 envios"||1.5.ToString("0.0",UIStrings.Format)!="1,5")throw new Exception("Portuguese switch failed.");
        language.PerformClick();Application.DoEvents();
        english.PerformClick();languages.Close();Application.DoEvents();
        if(language.Text!="English"||portuguese.Checked||!english.Checked)throw new Exception("Incorrect English selection.");
        if(UIStrings.Portuguese||!OnAir||!expanded||channel!=1||sendItem.Text!="Stop sending"||menu.Items[0].Text!="Open dashboard"||details.AccessibleName!="Back to dashboard"||!tray.Text.Contains("Waiting")||UIStrings.Count(1)!="1 update"||1.5.ToString("0.0",UIStrings.Format)!="1.5")throw new Exception("English switch failed.");
        Console.WriteLine("OK  English and Brazilian Portuguese, menu, tooltips, decimals, fan source and sending state.");
        hideKey.PerformClick();Application.DoEvents();
        if(!OnAir||Visible||!sendItem.Enabled)throw new Exception("Sending state was lost.");
        sendItem.PerformClick();if(OnAir)throw new Exception("Failed to stop updates from the tray.");
        menu.Items[3].PerformClick();Application.DoEvents();
        if(!IsDisposed||tray.Visible)throw new Exception("Failed to exit.");
    }
}
internal sealed class SelectorMenu:ContextMenuStrip {
    internal SelectorMenu(){
        AutoSize=false;ShowImageMargin=false;Padding=new Padding(4);
        BackColor=Art.Surface;ForeColor=Art.Ink;Renderer=new TrayRenderer();
    }
    internal bool IsOpen(Control button){return Visible && SourceControl==button;}
    internal bool BeginToggle(Control button){
        if(!Visible)return true;
        bool same=IsOpen(button);
        Close();
        return !same;
    }
    protected override void OnClosing(ToolStripDropDownClosingEventArgs e){
        var button=SourceControl as ActionKey;
        base.OnClosing(e);
        if(button!=null && !e.Cancel && e.CloseReason==ToolStripDropDownCloseReason.AppClicked &&
           (Control.MouseButtons & MouseButtons.Left)!=0 && button.ClientRectangle.Contains(button.PointToClient(Control.MousePosition)))
            button.DismissingMenu=true;
    }
    protected override void OnClosed(ToolStripDropDownClosedEventArgs e){
        var button=SourceControl;
        base.OnClosed(e);
        if(button!=null)button.Invalidate();
    }
    internal void ShowFor(ActionKey button,int rowHeight,int gap,int minWidth=0){
        // WinForms otherwise measures the system menu font, not our owner-drawn rows.
        var anchor=button.RectangleToScreen(button.ClientRectangle);
        var area=Screen.FromRectangle(anchor).WorkingArea;
        int below=area.Bottom-anchor.Bottom-gap,above=anchor.Top-area.Top-gap;
        int height=Items.Count*rowHeight+Padding.Vertical;
        bool up=height>below && above>below;
        int limit=Math.Max(rowHeight+Padding.Vertical,up?above:below);
        Size=new Size(Math.Max(minWidth,button.Width),Math.Min(height,limit));
        foreach(ToolStripItem item in Items){
            item.AutoSize=false;item.Margin=Padding.Empty;
            item.Size=new Size(Width-Padding.Horizontal,rowHeight);
        }
        Show(button,button.Width-Width,up?-Height-gap:button.Height+gap);
        button.Invalidate();
    }
}
internal sealed class TrayRenderer:ToolStripProfessionalRenderer {
    internal TrayRenderer(){RoundedEdges=false;}
    protected override void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e){
        if(e.Item.Selected&&e.Item.Enabled)Art.Box(e.Graphics,4,1,e.Item.Width-8,e.Item.Height-2,5,Art.Selected);
    }
    protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e){
        var option=e.Item as ToolStripMenuItem;
        bool selected=option!=null&&option.Checked;
        e.TextColor=!e.Item.Enabled?Art.Muted:selected||e.Item.Selected?Art.Light:Art.Ink;
        if(option==null){base.OnRenderItemText(e);return;}
        Art.Quality(e.Graphics);
        // Ignore the system font baseline. Both menus use the full row for optical centering.
        Art.Text(e.Graphics,option.Text,15,0,option.Width-(selected?48:24),option.Height,13,e.TextColor);
        if(selected){
            Art.Quality(e.Graphics);
            int x=e.Item.Width-31,y=e.Item.Height/2;
            Art.Line(e.Graphics,x,y,x+4,y+4,Art.Light,2);
            Art.Line(e.Graphics,x+4,y+4,x+12,y-5,Art.Light,2);
        }
    }
    protected override void OnRenderSeparator(ToolStripSeparatorRenderEventArgs e){
        int y=e.Item.Height/2;
        Art.Line(e.Graphics,10,y,e.Item.Width-10,y,Art.Border);
    }
    protected override void OnRenderToolStripBorder(ToolStripRenderEventArgs e){using(var p=new Pen(Art.Border))e.Graphics.DrawRectangle(p,0,0,e.ToolStrip.Width-1,e.ToolStrip.Height-1);}
}
}
