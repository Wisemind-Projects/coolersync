// SPDX-License-Identifier: MPL-2.0
using System;
using System.Diagnostics;

namespace CoolerSync {
internal static partial class Test {
    sealed class FakePowerQuery : PowerCounter.IQuery {
        internal bool Available=true, Formats=true;
        internal int Reads, Disposals;
        internal uint Status;
        internal double Milliwatts=57212.5;
        public bool Collect() { return Available; }
        public bool TryFormat(out uint status,out double value) {
            Reads++;
            status=Status;
            value=Milliwatts;
            return Formats;
        }
        public void Dispose() { Disposals++; }
    }
    static void PowerCounterTests() {
        long ticks=0;
        int fallbacks=0;
        var fake=new FakePowerQuery();
        var power=new PowerCounter(fake,()=>{fallbacks++;return 42.0;},()=>ticks+=Stopwatch.Frequency);
        using(power) {
            Check(power.Read()==42 && fake.Reads==0,"WMI fallback primes the PDH rate counter");
            Check(power.Read()==57.2125 && fallbacks==1,"PDH retains fractional milliwatts");
            fake.Status=1;
            fake.Milliwatts=1000000;
            Check(power.Read()==1000,"New PDH data accepts the maximum valid package power");
            fake.Status=0x800007D1;
            Check(power.Read()==42,"Invalid PDH counter status falls back");
            fake.Status=0;
            fake.Formats=false;
            Check(power.Read()==42,"PDH formatting failure falls back");
            fake.Formats=true;
            foreach(double mw in new[]{Double.NaN,Double.PositiveInfinity,-1,0,1000000.1}) {
                fake.Milliwatts=mw;
                Check(power.Read()==42,"Invalid PDH power falls back");
            }
            fake.Milliwatts=25000;
            fake.Available=false;
            Check(power.Read()==42,"Unavailable PDH sample falls back");
            fake.Available=true;
            Check(power.Read()==42 && power.Read()==25,"PDH recovers after a failed collection");
            ticks+=5L*Stopwatch.Frequency;
            Check(power.Read()==42 && power.Read()==25,"PDH drops stale intervals after a pause");
        }
        power.Dispose();
        bool rejected=false;
        try { power.Read(); } catch(ObjectDisposedException) { rejected=true; }
        Check(fake.Disposals==1 && rejected,"PDH query closes once and rejects reuse");
    }
}
}
