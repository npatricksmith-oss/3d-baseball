// Management views share the front office's existing Slate primitives. Only
// integer IDs and fixed operation names enter requests. Rust validates them
// again against the open save, then returns the new committed snapshot.
static FString Ids(const TArray<int>& Members)
{
	return TEXT("[")+FString::JoinBy(Members,TEXT(","),[](int Id){return Int(Id);})+TEXT("]");
}

void FBbOffice::Submit(const FString& Op, const FString& Fields)
{
	if (Pending.IsValid()) return;
	if (!Writable()) { Notice=TEXT("Read-only session. Reopen without -BbReadOnly to make changes."); Refresh(); return; }
	Operation=Op;
	Confirm=false;
	const FString Json=TEXT("{\"op\":\"")+(Op=="trade" ? FString(TEXT("offer")) : Op)+TEXT("\"")+Fields+TEXT("}");
	if (Op=="sim" || Op=="play")
	{
		auto V=SNew(SVerticalBox);
		Add(V,Label(TEXT("3D  BASEBALL    /    LEAGUE"),16,Mint));
		Add(V,Label(TEXT("Playing day ")+Val(Options,"nextDay"),34),18);
		Add(V,Label(Op=="play" ? TEXT("Saving the day and opening the ballpark") : TEXT("Each completed day is saved."),17,Dim),10);
		if (Op=="sim" && Remaining>1)
			Add(V,Button(TEXT("Stop after this day"),[this]{ Remaining=1; Message(TEXT("Finishing this day"),TEXT("Returning to the Hub after the save")); }),26);
		Content->SetContent(Paint(V,Ink,FMargin(460,330,460,0)));
	}
	else Message(Op=="offseason" ? TEXT("Running the offseason") : TEXT("Front office"),TEXT("Checking the league and refreshing your club"));
	Pending=Async(EAsyncExecution::ThreadPool,[Reader=Source,Json]{return Reader->Command(Json);});
}

static BbLook::FBbClub LeagueUniform(const Obj& Team, int Side)
{
	// Earlier schema-1 libraries supply club names but no uniform. Keep the
	// default home/road colours unless the whole palette is available.
	auto C=BbLook::Clubs[Side];
	C.Place=Str(Team,"city").ToUpper();
	C.Name=Str(Team,"nickname").ToUpper();
	C.Chest=Side ? C.Name : C.Place;
	const Obj* Kit=nullptr;
	FString Cut;
	uint32 Primary, Accent, Fabric;
	if (!Team->TryGetObjectField(TEXT("uniform"),Kit) || !Kit || !Kit->IsValid()
		|| !(*Kit)->TryGetStringField(TEXT("cut"),Cut) || Cut.IsEmpty()
		|| !(*Kit)->TryGetNumberField(TEXT("primary"),Primary) || Primary>0xffffff
		|| !(*Kit)->TryGetNumberField(TEXT("accent"),Accent) || Accent>0xffffff
		|| !(*Kit)->TryGetNumberField(TEXT("home"),Fabric) || Fabric>0xffffff)
		return C;

	C.Cut=Cut;
	C.Cap.Color=C.Socks.Color=Color(Primary);
	C.Bill.Color=Color(Accent);
	const FLinearColor Home=Color(Fabric);
	C.Jersey.Color=Side ? Home : C.Cap.Color;
	C.Pants.Color=Side ? Home : Color(0xb5bac0);
	C.Trim=Side ? C.Cap.Color : Home;
	return C;
}

void FBbOffice::Watch()
{
	auto Started=MakeUnique<FBbSim>();
	if (!Host.IsValid() || !Source->StartPlayback(*Started))
	{
		Notice=TEXT("Day saved. Unable to start the 3D viewer.");
		Refresh();
		return;
	}
	auto* World=Host->GetWorld();
	auto* PC=World->GetFirstPlayerController();
	auto* Director=World->SpawnActorDeferred<ABbDirector>(ABbDirector::StaticClass(),FTransform::Identity);
	FString Match=TEXT("LEAGUE    /    ")+Abbr(Club);
	for (auto G : Games)
		if (InClub(G) && Flag(G,"final") && !Flag(G,"farm") && Num(G,"day")==Num(Data,"day"))
		{
			Match=Abbr(Num(G,"away"))+TEXT("   @   ")+Abbr(Num(G,"home"))+TEXT("    /    DAY ")+Val(G,"day");
			for (int Side=0; Side<2; ++Side)
			{
				const int Id=Num(G,Side ? "home" : "away");
				const Obj& Team=Teams[Id];
				auto& C=Started->Uniforms.Sides[Side];
				C=LeagueUniform(Team,Side);
				if (auto* Hud=Cast<ABbHUD>(PC->GetHUD()))
				{
					Hud->LeagueAbbr[Side]=Abbr(Id);
					Hud->LeagueName[Side]=Str(Team,"name");
					Hud->LeaguePrimary[Side]=C.Cap.Color;
					Hud->ClubColor[Side]=C.Bill.Color;
				}
			}
		}
	Director->SetLeagueGame(MoveTemp(Started),Match);
	PC->bShowMouseCursor=false;
	PC->SetInputMode(FInputModeGameOnly());
	Director->FinishSpawning(FTransform::Identity);
	Host->RemoveFromParent();
}

void FBbOffice::HubActions(Strip H,bool Today)
{
	if (!Writable()) Put(H,Label(TEXT("Read-only session"),15,Dim),1);
	else if (Finished()) Put(H,Button(TEXT("Draft & offseason   >"),[this]{ Navigate(TEXT("Draft")); },true,36),1);
	else
	{
		if (Today) Put(H,Button(TEXT("Play in 3D"),[this]{ Submit(TEXT("play"),TEXT(",\"club\":")+Int(Club)); },true,36));
		else Put(H,Label(TEXT("Off day"),15,Gold));
		for (int Days : {1,7,int(MAX_int32)})
		{
			Put(H,Button(Days==1 ? TEXT("Sim day") : Days==7 ? TEXT("Sim week") : TEXT("Sim to end"),
				[this,Days]{ Remaining=Days; Submit(TEXT("sim")); },false,36),0,6);
		}
	}
	Put(H,Button(TEXT("Schedule  >"),[this]{ Navigate(TEXT("Schedule")); },false,36),0,6);
}

void FBbOffice::ClearOffer()
{
	Give.Reset();
	Get.Reset();
	Feedback.Reset();
	Notice.Reset();
	Confirm=false;
	ListPage[0]=ListPage[1]=0;
}

Obj FBbOffice::FindPlayer(int Id) const
{
	for (auto P : Players) if (Num(P,"id")==Id) return P;
	return nullptr;
}

void FBbOffice::Select(int Id,bool Left,int Limit)
{
	auto& Set=Left ? Give : Get;
	Notice.Reset();
	Feedback.Reset();
	if (Set.Contains(Id)) Set.Remove(Id);
	else if (Set.Num()>=Limit) Notice=TEXT("Deselect a highlighted player before adding another.");
	else Set.Add(Id);
	Refresh();
}

Widget FBbOffice::PlayerList(int TeamId,int Active,bool Left,int Limit)
{
	auto Members=Players.FilterByPredicate([=](Obj P) {
		return Num(P,"team")==TeamId && (Active<0 || Flag(P,"active")==bool(Active));
	});
	Members.StableSort([](Obj A,Obj B) {
		if (Flag(A,"active")!=Flag(B,"active")) return Flag(A,"active");
		return BattingOrder(A)<BattingOrder(B);
	});
	const int Side=Left ? 0 : 1;
	const int Count=FMath::Max(1,FMath::DivideAndRoundUp(Members.Num(),10));
	const int At=ListPage[Side]=FMath::Clamp(ListPage[Side],0,Count-1);
	auto V=SNew(SVerticalBox);
	auto H=SNew(SHorizontalBox);
	FString Title=Active<0 ? Str(Teams[TeamId],"name") : Active ? TEXT("Active roster") : TEXT("Farm club");
	Put(H,Label(Title,16,Mint),1);
	Put(H,Button(TEXT("<"),[this,Side,Count]{ ListPage[Side]=(ListPage[Side]+Count-1)%Count; Refresh(); },false,32));
	Put(H,Label(Int(At+1)+TEXT(" / ")+Int(Count),14),0,12);
	Put(H,Button(TEXT(">"),[this,Side,Count]{ ListPage[Side]=(ListPage[Side]+1)%Count; Refresh(); },false,32),0,12);
	Add(V,Paint(Height(48,H),Stripe,FMargin(16,0)));
	Add(V,Line({{"SLOT",1.1f},{"PLAYER",3,Dim,true},{"POS",0.7f},{"AGE",0.7f},{"SALARY",1.35f},{"",0.4f}},-1));
	for (int I=At*10; I<FMath::Min(Members.Num(),At*10+10); ++I)
	{
		auto P=Members[I];
		const int Id=Num(P,"id");
		const bool Chosen=(Left ? Give : Get).Contains(Id);
		const FString Slot=Active<0 && !Flag(P,"active") ? TEXT("Farm") : Str(P,"slot");
		Add(V,Line({{Slot,1.1f,Dim},{Str(P,"name"),3,Chosen ? Mint : White,true},{Str(P,"role"),0.7f},
			{Val(P,"age"),0.7f},{Money(Num(P,"salary")),1.35f,Gold},{Chosen ? "-" : "+",0.4f,Mint}},
			I,[this,Id,Left,Limit]{ Select(Id,Left,Limit); },Chosen,37));
	}
	return V;
}

void FBbOffice::Moves(Stack V)
{
	auto Modes=SNew(SHorizontalBox);
	const TArray<FString> Names={"Call up","Batting & rotation","Defense"};
	for (int I=0; I<Names.Num(); ++I)
		Put(Modes,Button(Names[I],[this,I]{ ClearOffer(); View=I; Refresh(); },View==I),0,4);
	Add(V,Heading(TEXT("Roster moves  /  ")+Abbr(Viewer()),Modes));
	auto H=SNew(SHorizontalBox);
	Put(H,PlayerList(Viewer(),1,true,View ? 2 : 1),1,0,VAlign_Top);
	if (!View) Put(H,PlayerList(Viewer(),0,false,1),1,16,VAlign_Top);
	else
	{
		auto Order=SNew(SVerticalBox);
		const bool Rotation=View==1;
		Add(Order,BlockTitle(Rotation ? TEXT("PITCHING ROTATION") : TEXT("FIELD POSITIONS"),TEXT("SELECT TWO TO SWAP")));
		auto Starters=Players.FilterByPredicate([this,Rotation](Obj P){
			return Num(P,"team")==Viewer() && Flag(P,"active") &&
				(Rotation ? Str(P,"slot").StartsWith(TEXT("SP ")) : BattingOrder(P)<=9);
		});
		Starters.Sort([](Obj A,Obj B){return BattingOrder(A)<BattingOrder(B);});
		for (auto P : Starters)
		{
			const int Id=Num(P,"id");
			Add(Order,Line({{Str(P,"slot"),1,Mint},{Str(P,"name"),3,White,true},{Str(P,"hands"),0.7f,Dim},
				{Grade(P,Rotation ? "Command" : "Hands"),1.5f,Gold}},BattingOrder(P),
				[this,Id]{ Select(Id,true,2); },Give.Contains(Id),44));
		}
		if (Rotation)
		{
			Add(Order,BlockTitle(TEXT("PROBABLE STARTER"),TEXT("NEXT TURN")),16);
			Add(Order,Paint(Height(72,Label(Str(Teams[Viewer()],"starter"),20,Mint)),Panel,FMargin(20,0)));
			Add(Order,Label(TEXT("Gold shows command. Pitchers on short rest may be skipped."),14,Dim,false),12);
		}
		else Add(Order,Label(TEXT("Gold shows the scout’s hands grade."),14,Dim,false),10);
		Put(H,Order,1,16,VAlign_Top);
	}
	Add(V,H);
	auto Row=SNew(SHorizontalBox);
	const bool Ready=View ? Give.Num()==2 : Give.Num()==1 && Get.Num()==1;
	FString A=Give.IsEmpty() ? TEXT("Select active player") : Str(FindPlayer(Give[0]),"name");
	FString B=Ready ? Str(FindPlayer(View ? Give[1] : Get[0]),"name") : View ? TEXT("Select second player") : TEXT("Select farm player");
	Put(Row,Label((View ? TEXT("Swap   ") : TEXT("Down   "))+A,16,Gold),1);
	Put(Row,Label((View ? TEXT("With   ") : TEXT("Up   "))+B,16,Mint),1);
	Put(Row,Button(TEXT("Clear"),[this]{ ClearOffer(); Refresh(); }));
	auto Apply=Button(View ? TEXT("Swap slots") : TEXT("Confirm move"),[this]{
		if (!View) Submit(TEXT("swap"),TEXT(",\"up\":")+Int(Get[0])+TEXT(",\"down\":")+Int(Give[0]));
		else Submit(TEXT("lineup"),TEXT(",\"a\":")+Int(Give[0])+TEXT(",\"b\":")+Int(Give[1])+TEXT(",\"field\":")+(View==2 ? TEXT("true") : TEXT("false")));
	},Ready);
	Apply->SetEnabled(Ready && Writable() && !Finished());
	Put(Row,Apply,0,8);
	Add(V,Paint(Height(78,Row),Stripe,FMargin(20,0)),14);
	Hint=Finished() ? TEXT("Rosters reopen after the offseason.") :
		View==0 ? TEXT("A move resets both lineups. A player sent down must stay on the farm for ten league days.") :
		View==1 ? TEXT("Select two active hitters or two pitchers. A bench player takes the starter’s place.") :
		TEXT("Select two starting hitters to exchange positions without changing the batting order.");
}

void FBbOffice::Trades(Stack V)
{
	auto Tools=SNew(SHorizontalBox);
	const bool Open=Flag(Options,"tradeOpen");
	Put(Tools,Label(Open ? TEXT("THROUGH DAY  ")+Val(Options,"deadline") : TEXT("WINDOW CLOSED"),14,Open ? Mint : Coral));
	auto Cycle=[this](int Delta){
		do { Partner=(Partner+Delta+Teams.Num())%Teams.Num(); } while (Partner==Viewer());
		ClearOffer();
		Refresh();
	};
	Put(Tools,Button(TEXT("<"),[Cycle]{ Cycle(-1); }),0,22);
	Put(Tools,SNew(SBox).WidthOverride(270)[Label(Str(Teams[Partner],"name"),16,White,true,ETextJustify::Center)]);
	Put(Tools,Button(TEXT(">"),[Cycle]{ Cycle(1); }));
	Add(V,Heading(TEXT("Trade desk  /  ")+Abbr(Viewer()),Tools));
	auto Grid=SNew(SHorizontalBox);
	for (int Side=0; Side<2; ++Side)
	{
		auto Column=SNew(SVerticalBox);
		const int TeamId=Side ? Partner : Viewer();
		const auto& Picks=Side ? Get : Give;
		Add(Column,PlayerList(TeamId,-1,!Side,3));
		auto ListNames=FString::JoinBy(Picks,TEXT("   /   "),[this](int Id){return Str(FindPlayer(Id),"name");});
		if (Picks.IsEmpty()) ListNames=TEXT("Select up to three players");
		Add(Column,Paint(Height(46,Label((Side ? TEXT("GET    ") : TEXT("GIVE    "))+ListNames,14,Side ? Mint : Gold)),Bar,FMargin(16,0)),4);
		Put(Grid,Column,1,Side ? 16 : 0,VAlign_Top);
	}
	Add(V,Grid);
	auto Actions=SNew(SHorizontalBox);
	auto Act=[&](FString Name,Action Do,bool Ready,bool Highlight=false){
		auto B=Button(Name,MoveTemp(Do),Ready && Highlight,36);
		B->SetEnabled(Open && Ready && Writable());
		Put(Actions,B,0,6);
	};
	Put(Actions,Button(TEXT("Clear"),[this]{ ClearOffer(); Refresh(); },false,36));
	Act(TEXT("Shop player"),[this]{ Submit(TEXT("shop"),TEXT(",\"id\":")+Int(Give[0])); },Give.Num()==1);
	const FString Terms=TEXT(",\"partner\":")+Int(Partner)+TEXT(",\"give\":")+Ids(Give)+TEXT(",\"get\":")+Ids(Get);
	const bool Yes=Feedback && Feedback->HasField(TEXT("yes")) && Flag(Feedback,"yes");
	Act(TEXT("What would it take?"),[this,Terms]{ Submit(TEXT("offer"),Terms+TEXT(",\"commit\":false")); },!Get.IsEmpty(),!Yes);
	if (Feedback && Feedback->HasField(TEXT("add")))
	{
		const int Id=Num(Feedback,"add");
		Act(TEXT("+ ")+Str(FindPlayer(Id),"name"),[this,Id]{ Select(Id,true,3); },true,true);
	}
	Act(TEXT("Confirm trade"),[this,Terms]{ Submit(TEXT("trade"),Terms+TEXT(",\"commit\":true")); },Yes,true);
	Put(Actions,Label(TEXT("Cap room    ")+Abbr(Viewer())+TEXT("  ")+Money(Num(Teams[Viewer()],"room"))+
		TEXT("      ")+Abbr(Partner)+TEXT("  ")+Money(Num(Teams[Partner],"room")),14,Dim,true,ETextJustify::Right),1,14);
	Add(V,Height(54,Actions),4);
	if (Feedback && Feedback->HasField(TEXT("offers")))
	{
		auto Offers=SNew(SHorizontalBox);
		for (auto O : Rows(Feedback,"offers"))
		{
			const int Id=Num(O,"id"), Other=Num(O,"partner");
			Put(Offers,Button(Abbr(Other)+TEXT("   /   ")+Str(FindPlayer(Id),"name"),[this,Id,Other]{
				Partner=Other; ListPage[1]=0; Get={Id}; Feedback.Reset(); Notice=TEXT("Offer selected. Check the terms before confirming."); Refresh();
			},false,36),1,5);
		}
		Add(V,Offers);
	}
	Hint=TEXT("Shop one player for offers, or choose a return and ask the other club. Trades reset both lineups.");
}

void FBbOffice::Draft(Stack V)
{
	Add(V,Heading(TEXT("Draft board  /  ")+Abbr(Viewer()),Choices({"All prospects","Hitters","Pitchers","My board"},View)));
	auto Class=Rows(Data,"prospects");
	auto Pool=Class.FilterByPredicate([this](Obj P){
		return View==0 || (View==3 ? Num(P,"rank")>0 : Flag(P,"pitcher")==(View==2));
	});
	const int Pinned=Class.FilterByPredicate([](Obj P){return Num(P,"rank")>0;}).Num();
	if (View==3) Pool.Sort([](Obj A,Obj B){ return Num(A,"rank")<Num(B,"rank"); });
	auto HeaderRow=SNew(SHorizontalBox);
	Put(HeaderRow,Label(TEXT("CLASS  ")+Int(Num(Data,"season")+1)+TEXT("     /     ")+Int(Class.Num())+TEXT(" PROSPECTS     /     5 ROUNDS"),15,Mint),1);
	Put(HeaderRow,Label((Finished() ? TEXT("PICK  ") : TEXT("PROJECTED PICK  "))+Val(Options,"pick")+TEXT("     /     ")+Int(Pinned)+TEXT(" OF 15 PINNED"),14,Dim));
	Put(HeaderRow,Label(Flag(Options,"autoDraft") ? TEXT("SCOUTS PICK") : TEXT("PRIORITY ORDER"),14,Gold),0,30);
	Add(V,Paint(Height(54,HeaderRow),Panel,FMargin(18,0)));
	Range(Pool.Num(),10);
	Add(V,Line({{"PIN",0.7f},{"PROSPECT",2.55f,Dim,true},{"POS",0.7f},{"AGE",0.6f},{"BAT / ARM",1.1f},{"CONTROL / CMD",1.6f},
		{"PEAK CONTROL / CMD",1.85f},{"PEAK VISION / CRAFT",1.85f},{"SPEED",0.9f}},-1));
	for (int I=Page*10; I<FMath::Min(Pool.Num(),Page*10+10); ++I)
	{
		auto P=Pool[I];
		const bool Pitch=Flag(P,"pitcher"), Chosen=Num(P,"rank")>0;
		auto Peak=[P](FString Key){
			for (auto G : Rows(P,"grades")) if (Str(G,"name")==Key) return Str(G,"peak");
			return FString(TEXT("-"));
		};
		const FString Control=Pitch ? TEXT("Command") : TEXT("BatControl");
		Add(V,Line({{Chosen ? TEXT("#")+Val(P,"rank") : TEXT("+"),0.7f,Chosen ? Gold : Mint},{Str(P,"name"),2.55f,White,true},
			{Str(P,"role"),0.7f},{Val(P,"age"),0.6f},{Grade(P,Pitch ? "ArmSpeed" : "BatSpeed"),1.1f,Gold},
			{Grade(P,Control),1.6f},{Peak(Control),1.85f,Mint},{Peak(Pitch ? "PitchCraft" : "Vision"),1.85f,Mint},
			{Grade(P,"Speed"),0.9f}},I,[this,P]{ Submit(TEXT("rank"),TEXT(",\"id\":")+Val(P,"id")); },Chosen,42));
	}
	if (Pool.IsEmpty()) Add(V,Line({{"Select a prospect on the All prospects tab to pin him here.",1,Dim}},0));
	auto Actions=SNew(SHorizontalBox);
	FString Advice=Flag(Options,"autoDraft") ? TEXT("Automatic draft is on. Scouts will ignore your pins.") :
		TEXT("Pin in pick order. Scouts choose when no pins remain.");
	if (Confirm) Advice=TEXT("Run the draft, contracts and roster cuts, then start next season?");
	if (Feedback && Feedback->HasField(TEXT("picks")))
		Advice=TEXT("Drafted    ")+FString::JoinBy(Rows(Feedback,"picks"),TEXT("   /   "),[](Obj P){return Str(P,"name");});
	Put(Actions,Label(Advice,15,White),1);
	if (Finished() && Writable())
	{
		if (Confirm) Put(Actions,Button(TEXT("Cancel"),[this]{ Confirm=false; Refresh(); }));
		Put(Actions,Button(Confirm ? TEXT("Confirm offseason") : TEXT("Run offseason"),[this]{
			if (Confirm) Submit(TEXT("offseason")); else { Confirm=true; Refresh(); }
		},true),0,8);
	}
	else Put(Actions,Button(TEXT("Draft settings   >"),[this]{ Navigate(TEXT("Settings")); }));
	Add(V,Paint(Height(66,Actions),Stripe,FMargin(18,0)),12);
	Hint=TEXT("Select again to unpin. The draft runs after the championship. Prospects are listed by scouted value.");
}

void FBbOffice::Settings(Stack V)
{
	Add(V,Heading(TEXT("Settings  /  ")+Abbr(Viewer()),Label(Writable() ? TEXT("AUTOSAVE ON") : TEXT("READ ONLY"),15,Mint)));
	auto Grid=SNew(SHorizontalBox);
	auto Left=SNew(SVerticalBox);
	Add(Left,BlockTitle(TEXT("FRONT OFFICE"),Str(Teams[Viewer()],"name").ToUpper()));
	auto Switch=[this,Left](FString Name,FString Help,FString On,FString Off,FString Op,bool Enabled) {
		auto Text=SNew(SVerticalBox);
		Add(Text,Label(Name,19));
		Add(Text,Label(Help,14,Dim,false),8);
		auto B=Button(Enabled ? On : Off,[this,Op]{ Submit(Op); },Enabled);
		B->SetEnabled(Writable());
		Add(Left,Paint(Pair(Text,B,118),Panel,FMargin(22,0)),3);
	};
	Switch(TEXT("Weekly trades"),TEXT("Allow your general manager to trade players while you sim."),TEXT("Automatic"),TEXT("Manual"),TEXT("autoTrades"),Flag(Options,"autoTrades"));
	Switch(TEXT("Draft picks"),TEXT("Use the scouts’ order or take your pinned prospects first."),TEXT("Scouts only"),TEXT("My board"),TEXT("autoDraft"),Flag(Options,"autoDraft"));
	Switch(TEXT("Scouting fog for CPU clubs"),TEXT("Affects the whole league. Your reports always show ranges."),TEXT("Fog on"),TEXT("Fog off"),TEXT("fog"),Flag(Options,"fog"));
	Add(Left,BlockTitle(TEXT("OFFSEASON"),TEXT("AUTOMATIC")),16);
	Add(Left,Paint(Height(70,Label(TEXT("Your GM handles renewals, free agents, cuts and farm fill."),15,Dim,false)),Panel,FMargin(22,0)));
	Put(Grid,Left,1.55f,0,VAlign_Top);
	auto Right=SNew(SVerticalBox);
	Add(Right,BlockTitle(TEXT("SAVE FILE"),TEXT("LOCAL")));
	auto BoxBody=SNew(SVerticalBox);
	Add(BoxBody,Label(Str(Options,"file"),20,Gold));
	Add(BoxBody,Label(TEXT("Days, moves and settings save as you go."),15,Dim,false),14);
	auto Save=Button(TEXT("Save now"),[this]{ Submit(TEXT("save")); },true,48);
	auto Copy=Button(TEXT("Save a copy"),[this]{ Submit(TEXT("copy")); },false,48);
	Save->SetEnabled(Writable());
	Copy->SetEnabled(Writable());
	Add(BoxBody,Save,28);
	Add(BoxBody,Copy,10);
	Add(BoxBody,Label(TEXT("Copies stay beside the original file."),14,Dim,false),16);
	Add(Right,Paint(BoxBody,Panel,FMargin(24,28)));
	Add(Right,BlockTitle(TEXT("LEAGUE"),TEXT("SEASON  ")+Val(Data,"season")),16);
	Add(Right,Line({{"Clubs",2},{Int(Teams.Num())}},0));
	Add(Right,Line({{"Regular season days",2},{Val(Data,"days")}},1));
	Add(Right,Line({{"Salary cap",2},{Money(Num(Data,"cap")),1,Gold}},2));
	Put(Grid,Right,1,18,VAlign_Top);
	Add(V,Grid);
	Hint=TEXT("The scouting club owns these decisions. Browsing another team keeps your club selected for moves and trades.");
}
