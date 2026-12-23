// SPDX-License-Identifier: MPL-2.0
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

namespace CoolerSync {
// One persistent PDH query per WindowsData polling worker. The first sample
// primes the rate counter. WMI remains available on that tick and on failure.
internal sealed class PowerCounter : IDisposable {
    internal interface IQuery : IDisposable {
        bool Collect();
        bool TryFormat(out uint status, out double milliwatts);
    }

    readonly IQuery query;
    readonly Func<double?> fallback;
    readonly Func<long> clock;
    long previous;
    bool primed, disposed;

    internal PowerCounter() : this(new PdhQuery(), WindowsData.ReadPower, Stopwatch.GetTimestamp) {}
    internal PowerCounter(IQuery query, Func<double?> fallback, Func<long> clock) {
        this.query=query;
        this.fallback=fallback;
        this.clock=clock;
    }

    internal double? Read() {
        if(disposed)throw new ObjectDisposedException("PowerCounter");
        if(!query.Collect()) {
            primed=false;
            return fallback();
        }
        long now=clock();
        bool fresh=primed && now>previous && now-previous<=5L*Stopwatch.Frequency;
        previous=now;
        primed=true;
        uint status;
        double mw;
        // PDH_CSTATUS_VALID_DATA and PDH_CSTATUS_NEW_DATA are both usable.
        if(fresh && query.TryFormat(out status,out mw) && (status==0 || status==1)
            && mw>0 && mw<=1000000)return mw/1000.0;
        return fallback();
    }

    public void Dispose() {
        if(disposed)return;
        disposed=true;
        query.Dispose();
    }

    sealed class PdhQuery : SafeHandleZeroOrMinusOneIsInvalid, IQuery {
        const string Path=@"\Energy Meter(RAPL_Package0_PKG)\Power";
        const uint FormatDouble=0x200, NoScale=0x1000, NoCap100=0x8000;
        [StructLayout(LayoutKind.Explicit,Size=16)]
        struct Value {
            [FieldOffset(0)] public uint Status;
            [FieldOffset(8)] public double Milliwatts;
        }
        [DllImport("pdh.dll",CharSet=CharSet.Unicode,ExactSpelling=true)]
        static extern uint PdhOpenQueryW(string source,UIntPtr data,out IntPtr query);
        [DllImport("pdh.dll",CharSet=CharSet.Unicode,ExactSpelling=true)]
        static extern uint PdhAddEnglishCounterW(PdhQuery query,string path,UIntPtr data,out IntPtr counter);
        [DllImport("pdh.dll")]static extern uint PdhCollectQueryData(PdhQuery query);
        [DllImport("pdh.dll")]static extern uint PdhGetFormattedCounterValue(IntPtr counter,uint format,IntPtr type,out Value value);
        [DllImport("pdh.dll")]static extern uint PdhCloseQuery(IntPtr query);

        bool attempted;
        IntPtr counter;
        internal PdhQuery() : base(true) {}

        // Open lazily on the polling thread, never during dashboard construction.
        public bool Collect() {
            if(!attempted) {
                attempted=true;
                try {
                    IntPtr q;
                    if(PdhOpenQueryW(null,UIntPtr.Zero,out q)!=0)return false;
                    SetHandle(q);
                    IntPtr c;
                    if(PdhAddEnglishCounterW(this,Path,UIntPtr.Zero,out c)!=0) {
                        Dispose();
                        return false;
                    }
                    counter=c;
                } catch(DllNotFoundException) { return false; }
                  catch(EntryPointNotFoundException) { Dispose();return false; }
            }
            return counter!=IntPtr.Zero && PdhCollectQueryData(this)==0;
        }

        public bool TryFormat(out uint status,out double milliwatts) {
            Value value;
            uint result=PdhGetFormattedCounterValue(counter,FormatDouble|NoScale|NoCap100,IntPtr.Zero,out value);
            status=value.Status;
            milliwatts=value.Milliwatts;
            return result==0;
        }

        // Closing the query also releases its counter.
        protected override bool ReleaseHandle() { return PdhCloseQuery(handle)==0; }
    }
}
}
