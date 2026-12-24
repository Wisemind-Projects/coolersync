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
        internal Exception CollectError, FormatError;
        public bool Collect() {
            if(CollectError!=null)throw CollectError;
            return Available;
        }
        public bool TryFormat(out uint status,out double value) {
            Reads++;
            if(FormatError!=null)throw FormatError;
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
            Check(power.Read()==42 && !power.LastWasPdh && fake.Reads==0,"WMI fallback primes the PDH rate counter");
            Check(power.Read()==57.2125 && power.LastWasPdh && fallbacks==1,"PDH retains fractional milliwatts");
            fake.Status=1;
            fake.Milliwatts=1000000;
            Check(power.Read()==1000,"New PDH data accepts the maximum valid package power");
            fake.Status=0x800007D1;
            Check(power.Read()==42 && !power.LastWasPdh,"Invalid PDH counter status falls back");
            fake.Status=0;
            Check(power.Read()==42 && !power.LastWasPdh,"Invalid counter status requires a new baseline");
            fake.Formats=false;
            Check(power.Read()==42 && !power.LastWasPdh,"PDH formatting failure falls back");
            fake.Formats=true;
            foreach(double mw in new[]{Double.NaN,Double.PositiveInfinity,-1,0,1000000.1}) {
                fake.Milliwatts=mw;
                int reads=fake.Reads;
                Check(power.Read()==42 && power.Read()==42 && !power.LastWasPdh && fake.Reads==reads+1,
                    "Invalid PDH power falls back and requires a new baseline");
            }
            fake.Milliwatts=25000;
            fake.Available=false;
            Check(power.Read()==42,"Unavailable PDH sample falls back");
            fake.Available=true;
            Check(power.Read()==42 && power.Read()==25,"PDH recovers after a failed collection");
            ticks+=5L*Stopwatch.Frequency;
            Check(power.Read()==42 && power.Read()==25,"PDH drops stale intervals after a pause");
            foreach(var error in new Exception[]{new DllNotFoundException(),new EntryPointNotFoundException(),new BadImageFormatException()}) {
                fake.CollectError=error;
                Check(power.Read()==42 && !power.LastWasPdh,"PDH collection falls back on "+error.GetType().Name);
                fake.CollectError=null;
                Check(power.Read()==42 && !power.LastWasPdh && power.Read()==25 && power.LastWasPdh,
                    "PDH primes again after a collection exception");
                fake.FormatError=error;
                Check(power.Read()==42 && !power.LastWasPdh,"PDH formatting falls back on "+error.GetType().Name);
                fake.FormatError=null;
                Check(power.Read()==42 && !power.LastWasPdh && power.Read()==25 && power.LastWasPdh,
                    "PDH primes again after a formatting exception");
            }
        }
        power.Dispose();
        bool rejected=false;
        try { power.Read(); } catch(ObjectDisposedException) { rejected=true; }
        Check(fake.Disposals==1 && rejected,"PDH query closes once and rejects reuse");

        int calls=0;
        var failure=new DllNotFoundException();
        using(var broken=new PowerCounter(new FakePowerQuery(),()=>{calls++;throw failure;},()=>ticks)) {
            bool propagated=false;
            try { broken.Read(); } catch(DllNotFoundException ex) { propagated=ex==failure; }
            Check(propagated && calls==1 && !broken.LastWasPdh,"WMI exceptions propagate without a second fallback");
        }
    }
}
}
