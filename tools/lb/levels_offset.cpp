// Offset-aware copy of santai's Round 7 levels.cpp (ntwyman/santai 7c1be2c,
// solvers/experiments/math/r7/levels.cpp). Not an independent implementation.
// Ticket 24 (santa): bound a block of houses that sits at zero-based offset a
// on the road. A trip whose farthest local house is j costs 3 + a + j + 1, so
// each volume rise at local index i costs i + 4 + a in the fluid base and the
// excess charge at local index 0 is 4 + a instead of 4.
// Usage: levels_offset K threshold charge [offset]  (stdin: n then n weights)
// Changes from the original are marked "offset".
// Round 6 shadow, widened to ten 7-bit slots. Arguments cap, far threshold, far charge.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdlib>
#include <cstdint>
#include <iostream>
#include <vector>
using namespace std;
using Key=__uint128_t;
constexpr int INF=1000000000;
constexpr Key MASK=(Key(1)<<70)-1;
int threshold,charge;
struct State {Key packed; int cost, waste;};
struct Layer{
 vector<int> slots,used;
 vector<State> states;
 explicit Layer(int width):slots(64,-1){
    while(int(slots.size())<64*(width+8))slots.resize(slots.size()*2,-1);
 }
 void clear(){
    for(int h:used) slots[h]=-1;
    used.clear();states.clear();
 }
 void put(Key k,int cost,int w=0){
    auto hash=k*0x9e3779b97f4a7c15ULL;
    int h=(hash^(hash>>32))&(slots.size()-1);
    while(slots[h]!=-1){
        auto &a=states[slots[h]];
        if(a.packed==k){a.cost=min(a.cost,cost);a.waste=min(a.waste,w);return;}
        h=(h+1)&(slots.size()-1);
    }
    slots[h]=states.size();used.push_back(h);states.push_back({k,cost,w});
 }
 void trim(int k,int slack){
    if(int(states.size())<=k)return;
    if(getenv("R7_POOL")) cerr<<"P";
    nth_element(states.begin(),states.begin()+k-1,states.end(),[](State a,State b){return a.cost<b.cost;});
    int cut=states[k-1].cost;
    int least[5]={INF,INF,INF,INF,INF};
    int cheapest[5]={INF,INF,INF,INF,INF},j=0;
    for(auto st:states){
       if(st.cost<cut){states[j++]=st;continue;}
       int r=st.packed>>70;
       cheapest[r]=min(cheapest[r],st.cost);least[r]=min(least[r],st.waste);
    }
    states.resize(j);
    for(int r=0;r<=4;r++)if(cheapest[r]<INF){
        int waste=least[r]; assert(slack>=2*r+waste);
        states.push_back({(Key(r)<<70)+Key((slack-2*r-waste)/5),cheapest[r],waste});
    }
 }
};
Key add(Key key,int x){
    if(!x)return key;
    if(key>>63){
        int last=key>>63,second=(key>>56)&127;
        key&=(Key(1)<<63)-1;
        if(x<=second)x+=last;
        else key=add(key&((Key(1)<<56)-1),last+second);
    }
    int sh=0;
    while(((key>>sh)&127)>Key(x))sh+=7;
    Key mask=(Key(1)<<sh)-1;
    return (key&mask)+(Key(x)<<sh)+((key&~mask)<<7);
}
int main(int argc,char **argv){
 int n,k;
 if((argc!=4 && argc!=5)||!(cin>>n)||n<1||n>300000)return 1;
 int offset=argc==5?atoi(argv[4]):0; if(offset<0||offset>300000)return 1; // offset
 threshold=atoi(argv[2]); charge=atoi(argv[3]); if(threshold<3||threshold>5||charge<3||charge>threshold)return 1; k=atoi(argv[1]); if(k<1||k>100000)return 1;
 vector<int> c(n);
 for(auto& x:c)if(!(cin>>x)||x<=0||x>100||(x!=2 && x%5))return 1;
 vector<Layer> cur(threshold,Layer(k)),next(threshold,Layer(k));
 int slack=0;
 struct Far {int cost=INF,waste=INF;};
 array<Far,5> far;
 cur[0].put(0,0);
 long long base=0;
 for(int i=n-1;i>=0;i--){
    int rise=c[i]>slack,u=i?1:4+offset; // offset
    slack+=100*rise-c[i];
    if(rise)base+=i+4+offset; // offset
    for(auto& v:next)v.clear();
    array<Far,5> f{};
    auto pushFar=[&](int r,int v,int w){

        f[r].cost=min(f[r].cost,v+charge*u);
        f[r].waste=min(f[r].waste,w);
    };
    for(int r=0;r<5;r++)if(far[r].cost<INF){
        auto advance=[&](int credit,int increment){
            int w=far[r].waste+increment;
            pushFar(credit,far[r].cost,w);
            if(rise && slack+100*(threshold-1)>=2*credit+w)
                next[threshold-1].put((Key(credit)<<70)+Key((slack+100*(threshold-1)-2*credit-w)/5),far[r].cost+(threshold-1)*u,w);
        };
        if(c[i]!=2)advance(r,0);
        else if(r)advance(r-1,0);
        else{advance(1,1);advance(4,0);}
    }
    for(int e=0;e<threshold;e++)for(auto state:cur[e].states){
        Key p=state.packed; int v=state.cost;
        int t=e-rise;
        int credit=p>>70;
        Key key=p&MASK;
        if(c[i]==2 && credit){
            assert(t>=0);
            next[t].put((Key(credit-1)<<70)+key,v+t*u,state.waste);
            continue;
        }
        auto place=[&](int x,int remaining){
            int w=state.waste+(c[i]==2 && x==1);
            Key tag=Key(remaining)<<70;
            if(t>=0){
                int j=0;
                while(j<70 && ((key>>j)&127)>Key(x))j+=7;
                if(j<70 && ((key>>j)&127)==Key(x)){
                    Key mask=(Key(1)<<j)-1;
                    next[t].put(tag+(key&mask)+((key>>7)&~mask),v+t*u,w);
                    return;
                }
                for(int a=0,last=-1;a<j;a+=7){
                    int r=(key>>a)&127;
                    if(r==last)continue;
                    last=r;
                    Key m=(Key(1)<<a)-1;
                    next[t].put(tag+add((key&m)+((key>>7)&~m),r-x),v+t*u,w);
                }
            }
            if(t+1==threshold)pushFar(remaining,v,w);
            else next[t+1].put(tag+add(key,20-x),v+(t+1)*u,w);
        };
        if(c[i]==2){place(1,1);place(2,4);}
        else place(c[i]/5,credit);
    }
    far=f;
    for(int e=0;e<threshold;e++)next[e].trim(k,slack+100*e);
    cur.swap(next);
 }
 int ans=INF; for(auto f:far)ans=min(ans,f.cost);
 for(auto& a:cur)for(auto st:a.states)ans=min(ans,st.cost);
 cout<<base+ans<<'\n';
}
