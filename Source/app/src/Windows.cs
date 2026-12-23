// SPDX-License-Identifier: MPL-2.0
using System;
using System.Management;
using System.Runtime.InteropServices;
namespace CoolerSync {
public partial class WindowsData {
    public static double? ConvertPower(string name,ulong? mw) {
        return name=="RAPL_Package0_PKG" && mw.HasValue && mw>0 && mw<=1000000?(double?)(mw.Value/1000.0):null;
    }
    public static double? ReadPower(){
        using(var query=new ManagementObjectSearcher(@"root\CIMV2","SELECT Name,Power FROM Win32_PerfFormattedData_PowerMeterCounter_EnergyMeter WHERE Name='RAPL_Package0_PKG'")){
            query.Options.Timeout=TimeSpan.FromSeconds(4);
            using(var result=query.Get())foreach(ManagementObject m in result)using(m){
                if(m["Power"]==null)return null;
                return ConvertPower((string)m["Name"],Convert.ToUInt64(m["Power"]));
            }
        }
        return null;
    }
}

internal struct WindowsReading {
    internal DateTime Start;
    internal int? Cpu, Memory;
    internal double? Watts;
}

// The benchmark calls the same Windows-only stage as the dashboard.
internal sealed class WindowsCounters : IDisposable {
    [DllImport("kernel32.dll")]static extern bool GetSystemTimes(out ulong idle,out ulong kernel,out ulong user);
    [StructLayout(LayoutKind.Sequential)]class Memory {public uint length=64,load;public ulong total,avail,tp,ap,tv,av,ext;}
    [DllImport("kernel32.dll")]static extern bool GlobalMemoryStatusEx([In,Out] Memory m);
    ulong prevTotal,prevIdle;
    readonly PowerCounter package;
    internal bool LastWasPdh {get{return package!=null && package.LastWasPdh;}}
    internal WindowsCounters(bool usePdh=true){
        if(usePdh)package=new PowerCounter();
    }
    internal WindowsReading Poll(){
        DateTime start=DateTime.UtcNow;double? power=null;
        try {power=package==null?WindowsData.ReadPower():package.Read();}catch(Exception){power=null;}
        if((DateTime.UtcNow-start).TotalSeconds>5)power=null;
        var mem=new Memory();
        int? ram=GlobalMemoryStatusEx(mem)&&mem.load<=100?(int?)mem.load:null,cpu=null;
        ulong idle,kernel,user;
        if(GetSystemTimes(out idle,out kernel,out user)){
            ulong total=kernel+user;
            if(prevTotal!=0 && total>prevTotal && idle>=prevIdle && idle-prevIdle<=total-prevTotal)
                cpu=(int)Math.Round(100.0*(1-(double)(idle-prevIdle)/(total-prevTotal)));
            prevIdle=idle;prevTotal=total;
        }
        return new WindowsReading{Start=start,Cpu=cpu,Memory=ram,Watts=power};
    }
    public void Dispose(){if(package!=null)package.Dispose();}
}
}
