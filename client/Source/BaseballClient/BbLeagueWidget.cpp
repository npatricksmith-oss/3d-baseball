#include "BbLeagueWidget.h"
#include "BbLeagueSource.h"
#include "BbDirector.h"
#include "BbGameMode.h"
#include "Engine/World.h"
#include "GameFramework/PlayerController.h"
#include "BbLeagueStats.h"
#include "Async/Async.h"
#include "Algo/Reverse.h"
#include "Brushes/SlateColorBrush.h"
#include "Misc/CommandLine.h"
#include "Misc/AutomationTest.h"
#include "UnrealClient.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/Text/STextBlock.h"

namespace BbOffice
{
using Obj = TSharedPtr<FJsonObject>;
using List = TArray<Obj>;
using Widget = TSharedRef<SWidget>;
using Stack = TSharedRef<SVerticalBox>;
using Strip = TSharedRef<SHorizontalBox>;
using Action = TFunction<void()>;

static FString Str(const Obj& O, const FString& K) { return O->GetStringField(K); }
static int32 Num(const Obj& O, const FString& K) { return O->GetIntegerField(K); }
static bool Flag(const Obj& O, const FString& K) { return O->GetBoolField(K); }
static FString Int(int32 N) { return FString::FromInt(N); }
static FString Val(const Obj& O, const FString& K) { return Int(Num(O,K)); }
static FString Record(const Obj& T) { return Val(T,"wins") + TEXT(" - ") + Val(T,"losses"); }
static FString Percentage(const Obj& T)
{
	return Num(T,"wins")+Num(T,"losses") ? FString::Printf(TEXT("%.3f"),T->GetNumberField(TEXT("pct"))) : TEXT("-");
}
static FString Money(int32 N) { return FString::Printf(TEXT("$%.2fM"), N / 100.0); }

static List Rows(const Obj& O, const FString& K)
{
	List Result;
	for (auto& Item : O->GetArrayField(K)) Result.Add(Item->AsObject());
	return Result;
}

static FLinearColor Color(uint32 RGB)
{
	return FLinearColor::FromSRGBColor(FColor((RGB >> 16) & 255, (RGB >> 8) & 255, RGB & 255));
}

static const auto Ink = Color(0x081421), Panel = Color(0x112538), Stripe = Color(0x162D42);
static const auto Bar = Color(0x203C53), White = Color(0xF5FAFF), Dim = Color(0xB1C8D9);
static const auto Mint = Color(0x5BE7BB), Gold = Color(0xFFCA64), Coral = Color(0xFF8879);
static const auto Selected = Color(0x184548);

static Widget Label(const FString& S, int Size=16, FLinearColor Tint=White, bool Bold=true, ETextJustify::Type Align=ETextJustify::Left)
{
	return SNew(STextBlock).Text(FText::FromString(S)).Justification(Align)
		.Font(FCoreStyle::GetDefaultFontStyle(Bold ? "Bold" : "Regular", Size)).ColorAndOpacity(Tint)
		.OverflowPolicy(ETextOverflowPolicy::Ellipsis);
}

static Widget Paint(Widget Child, FLinearColor BG, FMargin Pad=0.f)
{
	return SNew(SBorder).BorderImage(FCoreStyle::Get().GetBrush("WhiteBrush"))
		.BorderBackgroundColor(BG).Padding(Pad)[Child];
}

static Widget Height(float H, Widget Child)
{
	return SNew(SBox).HeightOverride(H).VAlign(VAlign_Center)[Child];
}

static Widget Click(Widget Child, Action Do, FLinearColor BG)
{
	static const FButtonStyle Style = FButtonStyle()
		.SetNormal(FSlateColorBrush(FLinearColor::White))
		.SetHovered(FSlateColorBrush(FLinearColor(1.65f,1.65f,1.65f,1.f)))
		.SetPressed(FSlateColorBrush(FLinearColor(0.7f,0.7f,0.7f,1.f)))
		.SetNormalPadding(0.f).SetPressedPadding(0.f);
	return SNew(SButton).ButtonStyle(&Style).ButtonColorAndOpacity(BG)
		.ContentPadding(0.f).HAlign(HAlign_Fill).VAlign(VAlign_Fill).IsFocusable(false)
		.OnClicked_Lambda([Do=MoveTemp(Do)] { Do(); return FReply::Handled(); })[Child];
}

static Widget Button(const FString& S, Action Do, bool On=false, int H=40)
{
	return Click(SNew(SBox).Padding(FMargin(18,0))[Height(H,Label(S,14,On ? Ink : White,true,ETextJustify::Center))],
		MoveTemp(Do), On ? Mint : Bar);
}

static void Add(Stack V, Widget W, float Gap=0)
{
	V->AddSlot().AutoHeight().Padding(0,Gap,0,0)[W];
}

static void Put(Strip H, Widget W, float Weight=0, float Gap=0, EVerticalAlignment Align=VAlign_Center)
{
	auto Slot = H->AddSlot();
	Slot.VAlign(Align).Padding(Gap,0,0,0);
	if (Weight>0) Slot.FillWidth(Weight);
	else Slot.AutoWidth();
	Slot[W];
}

static Widget Pair(Widget Left, Widget Right, float H=48)
{
	auto Row = SNew(SHorizontalBox);
	Put(Row,Left,1);
	Put(Row,Right);
	return Height(H,Row);
}

static Widget BlockTitle(const FString& Name, const FString& Detail=TEXT(""))
{
	return Paint(Pair(Label(Name,15,Mint),Label(Detail,14,Dim),45),Bar,FMargin(19,0));
}

struct Cell
{
	FString Text;
	float Weight=1;
	FLinearColor Tint=White;
	bool Left=false;
};

static Widget Line(const TArray<Cell>& Cells, int Index, Action Do={}, bool Highlight=false, int H=44)
{
	auto Row = SNew(SHorizontalBox);
	const bool Header = Index<0;
	int I=0;
	for (const auto& C : Cells)
	{
		const bool Left = I++==0 || C.Left;
		Put(Row, Label(C.Text,Header ? 13 : 15, Header ? Dim : C.Tint, Header || Left || C.Tint!=White,
			Left ? ETextJustify::Left : ETextJustify::Center),C.Weight);
	}
	const auto BG = Header ? Bar : Highlight ? Selected : Index%2 ? Stripe : Panel;
	Widget W = SNew(SBox).Padding(FMargin(20,0))[Height(Header ? 40 : H,Row)];
	return Do ? Click(W,MoveTemp(Do),BG) : Paint(W,BG);
}

static Widget Metric(const FString& Key, const FString& Value, FLinearColor Tint=White, int Size=24)
{
	auto V = SNew(SVerticalBox);
	Add(V,Label(Key,13,Dim));
	Add(V,Label(Value,Size,Tint),4);
	return Paint(V,Panel,FMargin(22,14));
}

static FString Grade(const Obj& Player, const FString& Key)
{
	for (auto& V : Player->GetArrayField(TEXT("grades")))
	{
		auto G = V->AsObject();
		if (Str(G,"name")==Key) return Str(G,"now");
	}
	return TEXT("-");
}

static const TArray<FString> Tabs = {"Hub","Roster","Standings","Stats","Leaders","Schedule","Contracts","History","Moves","Trades","Draft","Settings"};
struct Route { FString Slug, Tab; int View=0; };
static const TArray<Route> Routes={
	{"hub","Hub"},{"roster","Roster"},{"farm","Roster",1},{"free-agents","Roster",2},
	{"standings","Standings"},{"stats","Stats"},{"pitching","Stats",1},{"fielding","Stats",2},
	{"advanced-batting","Stats",3},{"advanced-pitching","Stats",4},{"club-stats","Stats",5},{"player-seasons","Roster"},{"player-splits","Roster"},
	{"leaders","Leaders"},{"pitching-leaders","Leaders",1},{"physical","Leaders",2},{"player","Roster"},
	{"schedule","Schedule"},{"box","Schedule"},{"contracts","Contracts"},{"history","History"},
	{"champions","History",1},{"records","History",2},{"hall","History",3},{"news","History",4},{"club-news","History",5},
	{"moves","Moves"},{"lineup","Moves",1},{"trades","Trades"},{"draft","Draft"},{"settings","Settings"}
};
static constexpr int PageSize=12;
}

using namespace BbOffice;

static int BattingOrder(Obj P,bool VsLeft=false);

class FBbOffice
{
public:
	Widget Build(UBbLeagueWidget* Owner);
	void Tick();
	bool Key(FKey K);

private:
	TSharedRef<SBox> Content = SNew(SBox);
	TSharedRef<FBbLeagueSource> Source = MakeShared<FBbLeagueSource>();
	TFuture<Obj> Pending;
	Obj Data, Player, Game, Box, PlayerPage;
	TWeakObjectPtr<UBbLeagueWidget> Host;
	Obj Options, Feedback;
	FString Notice, Operation;
	TArray<int> Give, Get;
	int Partner=0, Remaining=0, ListPage[2]={0,0};
	bool Confirm=false;
	bool ConfirmClub=false;
	void Submit(const FString& Op, const FString& Fields=TEXT(""));
	void Watch();
	void HubActions(Strip H, bool Today);
	void Moves(Stack V);
	void Trades(Stack V);
	void Draft(Stack V);
	void Settings(Stack V);
	void Select(int Id, bool Left, int Limit);
	Obj FindPlayer(int Id) const;
	Widget PlayerList(int TeamId, int Active, bool Left, int Limit);
	int Viewer() const { return Num(Data,"viewer"); }
	bool Writable() const { return Flag(Options,"writable"); }
	bool Finished() const { return !Str(Data,"champion").IsEmpty(); }
	void ClearOffer();
	List Teams, Players, Games;
	FString Screen = TEXT("Hub");
	int Club=0, Page=0, ReturnPage=0, Pages=1, View=0, Level=0, CardView=0;
	bool PagePending=false;
	bool ClubOnly=false;
	FString SortKey;
	bool Ascending=false;
	int SortedTable=-1;
	FString Hint;
	int Shot=-1, WaitFrames=0;
	bool CheckButtons=false;
#if !UE_BUILD_SHIPPING
	bool CheckNavigation();
	int OfficeStep=-1;
	void CheckManagement();
#endif
	void OpenRoute(const FString& Slug);
	void Capture();

	Obj Team() const { return Teams[Club]; }
	FString Abbr(int Id) const { return Teams.IsValidIndex(Id) ? Str(Teams[Id],"abbr") : TEXT("FA"); }
	int Opp(const Obj& G) const { return Num(G,"home")==Club ? Num(G,"away") : Num(G,"home"); }
	bool InClub(const Obj& G) const { return Num(G,"home")==Club || Num(G,"away")==Club; }
	bool Detail() const { return Player || Game; }
	void Navigate(FString Name);
	void SwitchClub(int Delta);
	void ShowPlayer(Obj P);
	void ShowBox(Obj G);
	void SetCardView(int NewView);
	void ClubStats(Stack V);
	void CardStats(Stack V);
	void Refresh();
	void Message(const FString& Title, const FString& Detail);
	Widget Choices(TArray<FString> Labels, int& Selection);
	Widget Heading(const FString& Title, Widget Tools=SNullWidget::NullWidget);
	Widget Header();
	Widget Footer();
	void Range(int Count, int PerPage=PageSize);
	void Hub(Stack V);
	void Roster(Stack V);
	void Standings(Stack V);
	void Stats(Stack V);
	void Leaders(Stack V);
	void Card(Stack V);
	void Schedule(Stack V);
	void BoxScore(Stack V);
	void Contracts(Stack V);
	void History(Stack V);
};

Widget FBbOffice::Build(UBbLeagueWidget* Owner)
{
	Host=Owner;
	const TCHAR* Cmd = FCommandLine::Get();
	FString File;
	FParse::Value(Cmd,TEXT("BbLeague="),File);
	// A launch override is applied once. Returning from the park must respect
	// any switch made in the Hub since launch.
	int32 ViewerId=MAX_uint16;
	if (!Owner->GetWorld()->URL.HasOption(TEXT("BbReturn")))
		FParse::Value(Cmd,TEXT("BbClub="),ViewerId);
	if (FParse::Param(Cmd,TEXT("BbLeagueShots"))) Shot=0;
#if !UE_BUILD_SHIPPING
	CheckButtons=FParse::Param(Cmd,TEXT("BbLeagueCheck"));
	if (FParse::Param(Cmd,TEXT("BbOfficeCheck"))) OfficeStep=Owner->GetWorld()->URL.HasOption(TEXT("BbReturn")) ? 6 : 0;
	if (FParse::Param(Cmd,TEXT("BbClubCheck"))) OfficeStep=10;
#endif
	Message(TEXT("Opening league"),TEXT("Reading the saved standings and game logs"));
	const bool ReadOnly=FParse::Param(Cmd,TEXT("BbReadOnly")) || CheckButtons;
	Pending = Async(EAsyncExecution::ThreadPool,[Reader=Source,File,ViewerId,ReadOnly] { return Reader->Open(File,ViewerId,ReadOnly); });
	return Paint(SNew(SScaleBox).Stretch(EStretch::ScaleToFit)
		[SNew(SBox).WidthOverride(1600).HeightOverride(900)[Content]],Ink);
}

void FBbOffice::Message(const FString& Title, const FString& DetailText)
{
	auto V=SNew(SVerticalBox);
	Add(V,Label(TEXT("3D BASEBALL    /    FRONT OFFICE"),16,Mint));
	Add(V,Label(Title,34),24);
	Add(V,Label(DetailText,18,Dim),12);
	Content->SetContent(Paint(V,Ink,FMargin(88,320,88,0)));
}

void FBbOffice::Tick()
{
#if !UE_BUILD_SHIPPING
	if (OfficeStep>=0 && Data && !Pending.IsValid()) { CheckManagement(); return; }
#endif
	if (Shot>=0 && Data && !Pending.IsValid()) { Capture(); return; }
	if (!Pending.IsValid() || !Pending.IsReady()) return;
	auto Result=Pending.Get();
	Pending=TFuture<Obj>();
	if (Result->HasField(TEXT("error")))
	{
		const FString Why=Str(Result,"error");
#if !UE_BUILD_SHIPPING
		if (OfficeStep>=0)
		{
			UE_LOG(LogTemp, Error,TEXT("BB_OFFICE_CHECK %s"),*Why);
			FPlatformMisc::RequestExitWithStatus(false,1);
			return;
		}
#endif
		if (Data && !Operation.IsEmpty())
		{
			Remaining=0;
			Notice=Why;
			Operation.Reset();
			Refresh();
			return;
		}
		UE_LOG(LogTemp, Error, TEXT("League: %s"),*Why);
		Message(TEXT("Unable to read league"),Why);
		PagePending=false;
		if (Shot>=0 || CheckButtons) FPlatformMisc::RequestExitWithStatus(false,1);
		return;
	}
	if (Result->HasField(TEXT("teams")))
	{
		const bool Initial=!Data;
		Data=Result;
		Options=Data->GetObjectField(TEXT("office"));
		Teams=Rows(Data,"teams");
		Players=Rows(Data,"players");
		Games=Rows(Data,"games");
		if (!Initial)
		{
			const FString Done=Operation;
			Operation.Reset();
			if (Done=="myClub")
			{
				Partner=(Viewer()+1)%Teams.Num();
				Club=Viewer();
				ClearOffer();
			}
			Feedback=Data->GetObjectField(TEXT("result"));
			Notice=Str(Feedback,"note");
			if (Done=="play" && Flag(Feedback,"watch")) { Watch(); return; }
			if (Done=="sim" && --Remaining>0 && !Finished()) { Submit(TEXT("sim")); return; }
			if (Done=="swap" || Done=="lineup" || Done=="offseason" || Done=="trade")
			{
				Give.Reset();
				Get.Reset();
				Page=0;
			}
			Refresh();
			return;
		}
		Club=Viewer();
		Partner=(Viewer()+1)%Teams.Num();
		FString Slug=TEXT("hub");
		if (Shot<0) FParse::Value(FCommandLine::Get(),TEXT("BbScreen="),Slug);
		OpenRoute(Slug.ToLower());
	}
	else if (PagePending)
	{
		PagePending=false;
		if (Player && Num(Result,"id")==Num(Player,"id")) PlayerPage=Result;
		Refresh();
	}
	else
	{
		Box=Result;
		Refresh();
	}
#if !UE_BUILD_SHIPPING
	if (CheckButtons)
	{
		bool Passed=CheckNavigation();
		if (!Passed || !Pending.IsValid())
		{
			UE_LOG(LogTemp, Display, TEXT("BB_LEAGUE_CHECK %s"),Passed ? TEXT("passed") : TEXT("failed"));
			FPlatformMisc::RequestExitWithStatus(false,Passed ? 0 : 1);
		}
	}
#endif
}

void FBbOffice::OpenRoute(const FString& Slug)
{
	const Route* R=Routes.FindByPredicate([&](const Route& Entry){return Entry.Slug==Slug;});
	if (!R) { Message(TEXT("Unknown league screen"),Slug); return; }
	Navigate(R->Tab);
	if (Screen!="Standings") View=R->View;
	if (Slug.StartsWith(TEXT("player")))
	{
		for (auto P : Players)
			if (Num(P,"team")==Club && Flag(P,"active") && BattingOrder(P)==1)
			{
				ShowPlayer(P);
				if (Slug=="player-seasons") SetCardView(1);
				if (Slug=="player-splits") SetCardView(2);
				return;
			}
	}
	if (Slug=="box")
	{
		for (int I=Games.Num()-1; I>=0; --I)
			if (InClub(Games[I]) && Flag(Games[I],"final") && !Flag(Games[I],"farm")) { ShowBox(Games[I]); return; }
		View=1;
		Refresh();
		return;
	}
	Refresh();
}

// Ask Unreal for the composited viewport (including UMG). Let layout and font
// caching settle before each request, then wait until the capture is consumed.
void FBbOffice::Capture()
{
	if (FScreenshotRequest::IsScreenshotRequested()) return;
	if (++WaitFrames==10)
	{
		const FString File=FPaths::Combine(FPaths::ProjectSavedDir(),TEXT("LeagueShots"),Routes[Shot].Slug+TEXT(".png"));
		FScreenshotRequest::RequestScreenshot(File,true,false);
	}
	if (WaitFrames<15) return;
	WaitFrames=0;
	if (++Shot==Routes.Num())
	{
		Shot=-1;
		FPlatformMisc::RequestExit(false);
	}
	else OpenRoute(Routes[Shot].Slug);
}

void FBbOffice::Navigate(FString Name)
{
	ConfirmClub=false;
	ClearOffer();
	Screen=Name;
	if (Name=="Trades" && Club!=Viewer()) Partner=Club;
	Player.Reset();
	Game.Reset();
	Box.Reset();
	Page=View=Level=0;
	if (Screen=="Standings")
	{
		TArray<FString> Divisions;
		for (auto T : Teams) Divisions.AddUnique(Str(T,"division"));
		View=Divisions.IndexOfByKey(Str(Team(),"division"));
	}
	ClubOnly=false;
	SortedTable=-1;
	Refresh();
}

void FBbOffice::SwitchClub(int Delta)
{
	ConfirmClub=false;
	Club=(Club+Delta+Teams.Num())%Teams.Num();
	if (Screen=="Trades" && Club!=Viewer()) { Partner=Club; ClearOffer(); }
	if (Screen=="Standings") { Navigate(Screen); return; }
	Page=0;
	Player.Reset();
	Game.Reset();
	Refresh();
}

void FBbOffice::ShowPlayer(Obj P)
{
	Player=P;
	PlayerPage.Reset();
	CardView=0;
	ReturnPage=Page;
	Page=0;
	Refresh();
}

// The card's Seasons and Splits come from the stats engine (bb_league_player), read on a
// worker the first time a card asks for them.
void FBbOffice::SetCardView(int NewView)
{
	CardView=NewView;
	Page=0;
	if (NewView==0 || !Player || (PlayerPage && Num(PlayerPage,"id")==Num(Player,"id"))) { Refresh(); return; }
	PlayerPage.Reset();
	PagePending=true;
	Message(TEXT("Player statistics"),TEXT("Reading his seasons from the stats engine"));
	Pending=Async(EAsyncExecution::ThreadPool,[Reader=Source,Id=Num(Player,"id")] { return Reader->PlayerStats(Id); });
}

void FBbOffice::ShowBox(Obj G)
{
	Game=G;
	ReturnPage=Page;
	Page=0;
	Box.Reset();
	Message(TEXT("Box score"),TEXT("Reading the game log"));
	Pending=Async(EAsyncExecution::ThreadPool,[Reader=Source,Id=Num(G,"id")] { return Reader->Box(Id); });
}

bool FBbOffice::Key(FKey K)
{
	if (!Data || Pending.IsValid()) return false;
	if (K==EKeys::Escape || K==EKeys::BackSpace)
	{
		if (!Detail()) Navigate(TEXT("Hub"));
		else { Player.Reset(); Game.Reset(); Page=ReturnPage; Refresh(); }
	}
	else if (K==EKeys::Left || K==EKeys::Right) SwitchClub(K==EKeys::Left ? -1 : 1);
	else if (K==EKeys::PageUp || K==EKeys::PageDown)
	{
		Page=FMath::Clamp(Page+(K==EKeys::PageDown ? 1 : -1),0,Pages-1);
		Refresh();
	}
	else return false;
	return true;
}

Widget FBbOffice::Header()
{
	auto V=SNew(SVerticalBox);
	auto H=SNew(SHorizontalBox);
	Put(H,Paint(Height(68,Label(TEXT("   3D  BASEBALL   "),19,Ink)),Mint));
	Put(H,Label(TEXT("FRONT OFFICE"),18),0,24);
	Put(H,Label(FString::Printf(TEXT("SEASON %d     /     DAY %d     /     %s"),Num(Data,"season"),
		Num(Options,"nextDay"),*Str(Data,"phase").ToUpper()),14,Dim,true,ETextJustify::Center),1);
	Put(H,Button(TEXT("<"),[this]{ SwitchClub(-1); }));
	Put(H,SNew(SBox).WidthOverride(292)[Label(Str(Team(),"name"),17,White,true,ETextJustify::Center)]);
	Put(H,Button(TEXT(">"),[this]{ SwitchClub(1); }));
	Add(V,Paint(H,Panel,FMargin(40,0)));
	auto Nav=SNew(SHorizontalBox);
	for (const FString& Name : Tabs)
	{
		const bool On=Name==Screen;
		auto Tab=SNew(SVerticalBox);
		Add(Tab,Height(52,Label(Name.ToUpper(),15,On ? Mint : Dim,true,ETextJustify::Center)));
		Add(Tab,Paint(Height(4,SNullWidget::NullWidget),On ? Mint : Panel));
		Put(Nav,Click(Tab,[this,Name]{ Navigate(Name); },On ? Selected : Stripe),1);
	}
	Add(V,Paint(Nav,Stripe,FMargin(40,0)));
	return V;
}

Widget FBbOffice::Choices(TArray<FString> Labels, int& Selection)
{
	auto H=SNew(SHorizontalBox);
	for (int I=0; I<Labels.Num(); ++I)
	{
		Put(H,Button(Labels[I],[this,&Selection,I]{ Selection=I; Page=0; Refresh(); },I==Selection),0,4);
	}
	return H;
}

Widget FBbOffice::Heading(const FString& Title,Widget Tools)
{
	return Pair(Label(Title,27),Tools,80);
}

void FBbOffice::Range(int Count,int PerPage)
{
	Pages=FMath::Max(1,FMath::DivideAndRoundUp(Count,PerPage));
	Page=FMath::Clamp(Page,0,Pages-1);
}

Widget FBbOffice::Footer()
{
	auto H=SNew(SHorizontalBox);
	Put(H,Label(TEXT("SCOUTS   /   ")+Abbr(Num(Data,"viewer")),14,Mint));
	Put(H,Label(Notice.IsEmpty() ? Hint : Notice,14,Notice.IsEmpty() ? Dim : Gold,false),1,32);
	if (Pages>1)
	{
		Put(H,Button(TEXT("Prev"),[this]{ Page=(Page+Pages-1)%Pages; Refresh(); },false,34));
		Put(H,Label(Int(Page+1)+TEXT("  /  ")+Int(Pages),15),0,16);
		Put(H,Button(TEXT("Next"),[this]{ Page=(Page+1)%Pages; Refresh(); },false,34),0,16);
	}
	if (Detail()) Put(H,Button(TEXT("Back"),[this]{ Key(EKeys::Escape); },true,34),0,20);
	else
	{
		if (Screen=="Hub" && Writable() && Club!=Viewer() && !ConfirmClub)
			Put(H,Button(TEXT("Make this my club"),[this]{ ConfirmClub=true; Notice.Reset(); Refresh(); },true,34),0,12);
		Put(H,Button(TEXT("My club"),[this]{ SwitchClub(Viewer()-Club); },false,34),0,20);
	}
	return Paint(Height(56,H),Panel,FMargin(40,0));
}

void FBbOffice::Refresh()
{
	Pages=1;
	Hint=TEXT("Left / Right   Change club      •      PgUp / PgDn   Turn page      •      Esc   Home");
	auto V=SNew(SVerticalBox);
	Add(V,Header());
	auto Body=SNew(SVerticalBox);
	if (Player) Card(Body);
	else if (Game) BoxScore(Body);
	else if (Screen=="Hub") Hub(Body);
	else if (Screen=="Roster") Roster(Body);
	else if (Screen=="Standings") Standings(Body);
	else if (Screen=="Stats") Stats(Body);
	else if (Screen=="Leaders") Leaders(Body);
	else if (Screen=="Schedule") Schedule(Body);
	else if (Screen=="Contracts") Contracts(Body);
	else if (Screen=="History") History(Body);
	else if (Screen=="Moves") Moves(Body);
	else if (Screen=="Trades") Trades(Body);
	else if (Screen=="Draft") Draft(Body);
	else if (Screen=="Settings") Settings(Body);
	V->AddSlot().FillHeight(1).Padding(40,0)[Body];
	if (!Writable() && Notice.IsEmpty()) Hint=TEXT("Read only    /    ")+Hint;
	Add(V,Footer());
	Content->SetContent(V);
}

TSharedRef<SWidget> UBbLeagueWidget::RebuildWidget()
{
	SetIsFocusable(true);
	Office=MakeShared<FBbOffice>();
	return Office->Build(this);
}

void UBbLeagueWidget::NativeTick(const FGeometry& Geometry,float DeltaTime)
{
	Super::NativeTick(Geometry,DeltaTime);
	if (Office) Office->Tick();
}

FReply UBbLeagueWidget::NativeOnPreviewKeyDown(const FGeometry& Geometry,const FKeyEvent& Event)
{
	if (Office && Office->Key(Event.GetKey())) return FReply::Handled();
	return Super::NativeOnPreviewKeyDown(Geometry,Event);
}

void UBbLeagueWidget::ReleaseSlateResources(bool bReleaseChildren)
{
	Super::ReleaseSlateResources(bReleaseChildren);
	Office.Reset();
}

void FBbOffice::Hub(Stack V)
{
	const auto T=Team();
	if (ConfirmClub)
	{
		auto Prompt=SNew(SVerticalBox);
		Add(Prompt,Label(TEXT("MY CLUB    /    SEASON ")+Val(Data,"season")+TEXT("    /    DAY ")+Val(Options,"nextDay"),15,Mint));
		Add(Prompt,Label(TEXT("Take over the ")+Str(T,"name")+TEXT("?"),27),18);
		Add(Prompt,Label(TEXT("You’ll leave the ")+Str(Teams[Viewer()],"name")+TEXT(" and use ")+Abbr(Club)+TEXT(" scouting reports."),17),22);
		Add(Prompt,Label(TEXT("You’ll control roster moves, trades and draft picks for ")+Abbr(Club)+TEXT("."),17),8);
		Add(Prompt,Label(TEXT("Each club keeps its lineup, draft board and automatic settings."),16,Dim,false),20);
		Add(Prompt,Label(TEXT("This saves your choice without advancing the day."),16,Dim,false),8);
		auto Actions=SNew(SHorizontalBox);
		Put(Actions,Button(TEXT("Cancel"),[this]{ ConfirmClub=false; Refresh(); }));
		Put(Actions,Button(TEXT("Confirm switch"),[this]{
			ConfirmClub=false;
			Submit(TEXT("myClub"),TEXT(",\"club\":")+Int(Club));
		},true),0,12);
		Add(Prompt,Actions,32);
		Add(V,Paint(Prompt,Panel,FMargin(48,40)),96);
		Hint=TEXT("Esc   Cancel");
		return;
	}
	const FString Race=Str(T,"division");
	Add(V,Heading(Str(T,"name"),Label(Race.ToUpper()+TEXT("     /     RANK  ")+Val(T,"rank"),15,Mint)));
	auto Metrics=SNew(SHorizontalBox);
	Put(Metrics,Metric(TEXT("RECORD"),Record(T)),1);
	Put(Metrics,Metric(TEXT("RUN DIFFERENTIAL"),FString::Printf(TEXT("%+d"),Num(T,"rs")-Num(T,"ra")),
		Num(T,"rs")>=Num(T,"ra") ? Mint : Coral),1,10);
	Put(Metrics,Metric(TEXT("PAYROLL"),Money(Num(T,"payroll"))),1,10);
	Put(Metrics,Metric(TEXT("CAP ROOM"),Money(Num(T,"room")),Mint),1,10);
	Put(Metrics,Metric(TEXT("FARM RECORD"),Val(T,"farmWins")+TEXT(" - ")+Val(T,"farmLosses")),1,10);
	Add(V,Metrics);
	List Finals;
	Obj Today;
	for (auto G : Games)
	{
		if (Flag(G,"farm") || !InClub(G)) continue;
		if (Flag(G,"final")) Finals.Add(G);
		else if (Num(G,"day")==Num(Options,"nextDay")) Today=G;
	}
	auto Grid=SNew(SHorizontalBox);
	auto Left=SNew(SVerticalBox);
	Add(Left,BlockTitle(TEXT("TODAY"),Today ? TEXT("PROBABLE STARTERS") : TEXT("")));
	if (Today)
	{
		auto Match=SNew(SHorizontalBox);
		auto Side=[this](int Id, FString Venue)
		{
			auto ClubData=Teams[Id];
			auto Column=SNew(SVerticalBox);
			auto Accent=Club==Id ? Mint : Gold;
			Add(Column,Label(Venue,13,Dim,true,ETextJustify::Center));
			Add(Column,Label(Abbr(Id),41,Accent,true,ETextJustify::Center),3);
			Add(Column,Label(Str(ClubData,"name"),19,White,true,ETextJustify::Center),1);
			Add(Column,Label(Str(ClubData,"starter"),16,Dim,false,ETextJustify::Center),5);
			return Column;
		};
		Put(Match,Side(Num(Today,"away"),TEXT("AWAY")),1);
		Put(Match,Label(TEXT("@"),29,Dim));
		Put(Match,Side(Num(Today,"home"),TEXT("HOME")),1);
		Add(Left,Paint(Height(168,Match),Panel,FMargin(10,0)));
	}
	else
	{
		auto Winner=Str(Data,"champion");
		Add(Left,Paint(Height(168,Label(Winner.IsEmpty() ? TEXT("No game scheduled") : TEXT("Champions   /   ")+Winner,
			25,Gold,true,ETextJustify::Center)),Panel));
	}
	auto Actions=SNew(SHorizontalBox);
	HubActions(Actions,Today.IsValid());
	Add(Left,Paint(Height(54,Actions),Stripe,FMargin(20,0)));
	Add(Left,BlockTitle(TEXT("LAST FIVE"),TEXT("SELECT A FINAL FOR THE BOX SCORE")),14);
	for (int I=0; I<FMath::Min(5,Finals.Num()); ++I)
	{
		auto G=Finals[Finals.Num()-I-1];
		bool Home=Num(G,"home")==Club;
		int For=Num(G,Home ? "homeRuns" : "awayRuns"), Against=Num(G,Home ? "awayRuns" : "homeRuns");
		Add(Left,Line({{TEXT("Day ")+Val(G,"day"),1,Dim},{Home ? TEXT("vs") : TEXT("at"),0.6f,Dim},
			{Str(Teams[Opp(G)],"name"),2.7f,White,true},{For>Against ? TEXT("W") : TEXT("L"),0.5f,For>Against ? Mint : Coral},
			{Int(For)+TEXT(" - ")+Int(Against),1.2f},{TEXT(">"),0.3f,Dim}},I,[this,G]{ShowBox(G);},false,37));
	}
	if (Finals.IsEmpty()) Add(Left,Line({{TEXT("Results appear after the first game."),1,Dim}},0));
	Put(Grid,Left,1.35f,0,VAlign_Top);
	auto Right=SNew(SVerticalBox);
	Add(Right,BlockTitle(TEXT("STANDINGS"),Race.ToUpper()));
	List Order=Teams.FilterByPredicate([Race](Obj A){return Str(A,"division")==Race;});
	Order.Sort([](Obj A,Obj B){return Num(A,"rank")<Num(B,"rank");});
	for (int I=0; I<FMath::Min(10,Order.Num()); ++I)
	{
		auto A=Order[I];
		const int Id=Num(A,"id");
		Add(Right,Line({{Val(A,"rank"),0.45f,Dim},{Str(A,"name"),3,Id==Club ? Mint : White,true},
			{Record(A),1.2f},{Percentage(A),1,Dim}},I,
			[this,Id]{SwitchClub(Id-Club);},Id==Club,41));
	}
	Add(Right,Button(TEXT("Full standings   >"),[this]{ Navigate(TEXT("Standings")); }),10);
	Put(Grid,Right,1,18,VAlign_Top);
	Add(V,Grid,18);
	Hint=TEXT("Select a club to visit its front office.   Left / Right   Change club");
}

#include "BbLeagueManagement.inl"

#if WITH_DEV_AUTOMATION_TESTS
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FBbLeagueUniformTest, "Baseball.LeaguePlayback.Uniform",
	EAutomationTestFlags_ApplicationContextMask | EAutomationTestFlags::EngineFilter)

bool FBbLeagueUniformTest::RunTest(const FString&)
{
	Obj Team=MakeShared<FJsonObject>();
	Team->SetStringField(TEXT("city"),TEXT("Boston"));
	Team->SetStringField(TEXT("nickname"),TEXT("Pilots"));
	const auto Away=LeagueUniform(Team,0);
	TestTrue(TEXT("No uniform uses road colours"), !Away.IsLeague() && Away.Jersey.Color==BbLook::Clubs[0].Jersey.Color);
	TestEqual(TEXT("Road lettering"), Away.Chest, FString(TEXT("BOSTON")));
	Team->SetStringField(TEXT("uniform"),TEXT("bad"));
	TestFalse(TEXT("Wrong type uses defaults"), LeagueUniform(Team,1).IsLeague());
	Obj Kit=MakeShared<FJsonObject>();
	Team->SetObjectField(TEXT("uniform"),Kit);
	Kit->SetStringField(TEXT("cut"),TEXT("raglan"));
	Kit->SetNumberField(TEXT("primary"),0x123456);
	Kit->SetNumberField(TEXT("accent"),0xfedcba);
	TestTrue(TEXT("Partial uniform keeps home cap"), LeagueUniform(Team,1).Cap.Color==BbLook::Clubs[1].Cap.Color);
	Kit->SetNumberField(TEXT("home"),0xeeeeee);
	const auto Home=LeagueUniform(Team,1);
	TestTrue(TEXT("Complete uniform uses club colours"), Home.IsLeague() && Home.Cap.Color==Color(0x123456)
		&& Home.Jersey.Color==Color(0xeeeeee) && Home.Chest==TEXT("PILOTS"));
	return true;
}
#endif

static int BattingOrder(Obj P,bool VsLeft)
{
	const FString Slot=Str(P,VsLeft ? "slotLeft" : "slot");
	return Slot.StartsWith(TEXT("SP ")) ? 10+FCString::Atoi(*Slot.RightChop(3)) :
		Slot==TEXT("Bench") ? 20 : FCString::Atoi(*Slot);
}

void FBbOffice::Roster(Stack V)
{
	Add(V,Heading(TEXT("Roster  /  ")+Abbr(Club),Choices({"Active 26","Farm","Free agents"},View)));
	auto Members=Players.FilterByPredicate([this](Obj P){
		return View==2 ? Num(P,"team")<0 : Num(P,"team")==Club && Flag(P,"active")== (View==0);
	});
	Members.StableSort([](Obj A,Obj B){return BattingOrder(A)<BattingOrder(B);});
	Range(Members.Num());
	Add(V,Line({{"LINEUP",1.1f},{"PLAYER",2.7f,Dim,true},{"POS",0.7f},{"AGE",0.65f},{"B / T",0.75f},
		{"BAT / ARM",1.1f},{"CONTROL / CMD",1.7f},{"VISION / CRAFT",1.7f},{"SPEED",0.8f},{View==2 ? "ASK" : "SALARY",1.1f}},-1));
	for (int I=Page*PageSize; I<FMath::Min(Members.Num(),(Page+1)*PageSize); ++I)
	{
		auto P=Members[I];
		bool Pitch=Flag(P,"pitcher");
		int Amount=Num(P,View==2 ? "ask" : "salary");
		Add(V,Line({{Str(P,"slot"),1.1f,Mint},{Str(P,"name"),2.7f,White,true},{Str(P,"role"),0.7f},{Val(P,"age"),0.65f},
			{Str(P,"hands"),0.75f},{Grade(P,Pitch ? "ArmSpeed" : "BatSpeed"),1.1f,Gold},
			{Grade(P,Pitch ? "Command" : "BatControl"),1.7f},{Grade(P,Pitch ? "PitchCraft" : "Vision"),1.7f},
			{Grade(P,"Speed"),0.8f},{Amount ? Money(Amount) : TEXT("-"),1.1f}},I,[this,P]{ShowPlayer(P);}));
	}
	if (Members.IsEmpty()) Add(V,Line({{"No players available."}},0));
	Hint=TEXT("Select a player for all grades.   Hitters use the first label, pitchers the second.   Parentheses show scouting ranges.");
}

void FBbOffice::Standings(Stack V)
{
	TArray<FString> Divisions;
	for (auto T : Teams) Divisions.AddUnique(Str(T,"division"));
	const FString Division=Divisions[View];
	Add(V,Heading(TEXT("Standings  /  ")+Division,Divisions.Num()>1 ?
		Pair(Button(TEXT("<   Previous division"),[this,N=Divisions.Num()]{View=(View+N-1)%N; Refresh();}),
			Button(TEXT("Next division   >"),[this,N=Divisions.Num()]{View=(View+1)%N; Refresh();})) : Label(TEXT("REGULAR SEASON"),14,Mint)));
	List Order=Teams.FilterByPredicate([&](Obj T){return Str(T,"division")==Division;});
	Order.Sort([](Obj A,Obj B){return Num(A,"rank")<Num(B,"rank");});
	Range(Order.Num());
	Add(V,Line({{"#",0.5f},{"CLUB",3.6f,Dim,true},{"W"},{"L"},{"PCT"},{"GB"},{"RS"},{"RA"},{"DIFF"},{"HOME",1.3f},{"ROAD",1.3f}},-1));
	for (int I=Page*PageSize; I<FMath::Min(Order.Num(),(Page+1)*PageSize); ++I)
	{
		auto T=Order[I];
		int Id=Num(T,"id"), Diff=Num(T,"rs")-Num(T,"ra");
		Add(V,Line({{Val(T,"rank"),0.5f,Dim},{Str(T,"name"),3.6f,Id==Club ? Mint : White,true},
			{Val(T,"wins")},{Val(T,"losses")},{Percentage(T),1,Gold},
			{I ? FString::Printf(TEXT("%.1f"),T->GetNumberField(TEXT("gb"))) : TEXT("-")},{Val(T,"rs")},{Val(T,"ra")},
			{FString::Printf(TEXT("%+d"),Diff),1,Diff<0 ? Coral : Mint},{Str(T,"home"),1.3f},{Str(T,"road"),1.3f}},I,
			[this,Id]{Club=Id; Navigate(TEXT("Roster"));},Id==Club));
	}
	Hint=TEXT("Select a club for its roster.   GB   Games behind      RS   Runs scored      RA   Runs allowed");
}

namespace BbOffice
{
static FString Deal(Obj P)
{
	if (Num(P,"team")<0) return TEXT("Free agent");
	if (Flag(P,"unclocked")) return TEXT("Pre-debut");
	return FString(Flag(P,"rookie") ? TEXT("Rookie") : TEXT("Standard"))+TEXT("  /  S")+Val(P,"last");
}
}

void FBbOffice::Stats(Stack V)
{
	auto Tools=SNew(SHorizontalBox);
	TArray<FString> Names;
	for (const auto& Table : Tables) Names.Add(Table.Title);
	Names.Add(TEXT("Clubs"));
	Put(Tools,Choices(Names,View));
	Put(Tools,Choices({"Season","Farm","Playoffs"},Level),0,18);
	if (View!=ClubView) Put(Tools,Button(ClubOnly ? TEXT("Show league") : TEXT("Only ")+Abbr(Club),[this]{ClubOnly=!ClubOnly; Page=0; Refresh();}),0,18);
	if (View==ClubView) { Add(V,Heading(TEXT("Club stats"),Tools)); ClubStats(V); return; }
	Add(V,Heading(ClubOnly ? Abbr(Club)+TEXT(" stats") : TEXT("League stats"),Tools));
	List Lines=Players.FilterByPredicate([this](Obj P){return (!ClubOnly || Num(P,"team")==Club) && Stat(P,Level,View).IsValid();});
	const auto& Table=Tables[View];
	if (SortedTable!=View)
	{
		SortedTable=View;
		SortKey=Table.DefaultSort;
		Ascending=false;
	}
	Lines.StableSort([this](const Obj& A,const Obj& B){
		const auto L=Stat(A,Level,View), R=Stat(B,Level,View);
		if (!L->HasField(SortKey) || !R->HasField(SortKey)) return L->HasField(SortKey);
		const double X=RankValue(L,SortKey), Y=RankValue(R,SortKey);
		return Ascending ? X<Y : X>Y;
	});
	Range(Lines.Num());
	const float PlayerWidth=Table.Line=="field" ? 2.f : 3.8f;
	auto Weight=[](const FString& K){return K.Len()>=3 || K=="IP" ? 1.25f : 0.85f;};
	auto HeaderRow=SNew(SHorizontalBox);
	Put(HeaderRow,Label(TEXT("PLAYER"),13,Dim),PlayerWidth);
	Put(HeaderRow,Label(TEXT("CLUB"),13,Dim,true,ETextJustify::Center),1.1f);
	for (const auto& K : Table.Columns)
	{
		const auto Title=Label(K,13,K==SortKey ? Gold : Dim,true,ETextJustify::Center);
		// A batter's K% and a pitcher's BB% are best when low; a pitcher's K% and a batter's BB% when high.
		const bool LowFirst=LowIsBest.Contains(K) || (K=="K%" && Table.Line=="batAdv") || (K=="BB%" && Table.Line=="pitAdv");
		Put(HeaderRow,Click(Height(40,Title),[this,K,LowFirst]{
			Ascending=K==SortKey ? !Ascending : LowFirst;
			SortKey=K;
			Page=0;
			Refresh();
		},K==SortKey ? Selected : Bar),Weight(K));
	}
	Add(V,Paint(HeaderRow,Bar,FMargin(20,0)));
	for (int I=Page*PageSize; I<FMath::Min(Lines.Num(),(Page+1)*PageSize); ++I)
	{
		auto P=Lines[I];
		auto S=Stat(P,Level,View);
		TArray<Cell> Cells={{Str(P,"name"),PlayerWidth},{Abbr(Num(P,"team")),1.1f,Dim}};
		for (const auto& K : Table.Columns)
			Cells.Add({FormatStat(S,K),Weight(K),K==SortKey ? Gold : White});
		Add(V,Line(Cells,I,[this,P]{ShowPlayer(P);},Num(P,"team")==Club));
	}
	if (Lines.IsEmpty()) Add(V,Line({{"No appearances at this level yet."}},0));
	Hint=SortKey+(Ascending ? TEXT(" low to high") : TEXT(" high to low"))+
		TEXT("   /   Select a column to sort or a player for his card.   Current clubs shown.");
	if (Table.Line=="batAdv") Hint+=TEXT("   OPS+ and wRC+ average 100. Higher is better.   WAR means wins above replacement.");
	if (Table.Line=="pitAdv") Hint+=TEXT("   ERA+ 100 is the league average, above is better.   WAR: wins above replacement.");
}

// One row for each club, from the stats engine (Teams[i].stats). Select a club for its roster.
void FBbOffice::ClubStats(Stack V)
{
	struct Entry { Obj T; Obj S; };
	TArray<Entry> Rowset;
	for (auto T : Teams)
	{
		auto All=T->GetObjectField(TEXT("stats"));
		if (All->HasField(Periods[Level])) Rowset.Add({T,All->GetObjectField(Periods[Level])});
	}
	if (SortedTable!=View)
	{
		SortedTable=View;
		SortKey=TEXT("WAR");
		Ascending=false;
	}
	Rowset.StableSort([this](const Entry& A,const Entry& B){
		if (!A.S->HasField(SortKey) || !B.S->HasField(SortKey)) return A.S->HasField(SortKey);
		const double X=RankValue(A.S,SortKey), Y=RankValue(B.S,SortKey);
		return Ascending ? X<Y : X>Y;
	});
	Range(Rowset.Num());
	auto HeaderRow=SNew(SHorizontalBox);
	Put(HeaderRow,Label(TEXT("CLUB"),13,Dim),3.6f);
	for (const auto& K : ClubColumns)
	{
		const auto Title=Label(K,13,K==SortKey ? Gold : Dim,true,ETextJustify::Center);
		Put(HeaderRow,Click(Height(40,Title),[this,K]{
			Ascending=K==SortKey ? !Ascending : LowIsBest.Contains(K);
			SortKey=K;
			Page=0;
			Refresh();
		},K==SortKey ? Selected : Bar),1);
	}
	Add(V,Paint(HeaderRow,Bar,FMargin(20,0)));
	for (int I=Page*PageSize; I<FMath::Min(Rowset.Num(),(Page+1)*PageSize); ++I)
	{
		auto T=Rowset[I].T;
		auto S=Rowset[I].S;
		const int Id=Num(T,"id");
		TArray<Cell> Cells={{Str(T,"name"),3.6f,Id==Club ? Mint : White,true}};
		for (const auto& K : ClubColumns)
			Cells.Add({FormatStat(S,K),1,K==SortKey ? Gold : White});
		Add(V,Line(Cells,I,[this,Id]{Club=Id; Navigate(TEXT("Roster"));},Id==Club));
	}
	if (Rowset.IsEmpty()) Add(V,Line({{"No games at this level yet."}},0));
	Hint=SortKey+(Ascending ? TEXT(" low to high") : TEXT(" high to low"))+
		TEXT("   /   Select a column to sort or a club for its roster.   OPS+ and ERA+: 100 is the league average.   WAR: its hitters' and pitchers' wins above replacement added up.   DER: balls in play turned into outs.");
}

// The card's Seasons and Splits tabs (the stats engine's player page).
void FBbOffice::CardStats(Stack V)
{
	auto P=Player;
	const bool Pitcher=Flag(P,"pitcher");
	const int TeamId=Num(P,"team");
	const int Period=Flag(P,"active") || TeamId<0 ? 0 : 1;
	if (!PlayerPage) { Add(V,Line({{"No statistics for this player."}},0)); return; }
	// This season, in tiles.
	if (auto Adv=Stat(P,Period,Pitcher ? 4 : 3))
	{
		const TArray<FString> Keys=Pitcher ? TArray<FString>{"ERA","ERA+","FIP","WHIP","K/9","BB/9","WAR"} :
			TArray<FString>{"OPS+","wRC+","wOBA","wRAA","BsR","EV","WAR"};
		auto Tiles=SNew(SHorizontalBox);
		Put(Tiles,Metric(Period ? TEXT("FARM") : TEXT("THIS SEASON"),FormatStat(Adv,Pitcher ? "IP" : "PA")+(Pitcher ? TEXT(" IP") : TEXT(" PA")),Mint,22),1.3f);
		for (const auto& K : Keys) Put(Tiles,Metric(K,FormatStat(Adv,K),K=="WAR" ? Gold : White,22),1,10);
		Add(V,Tiles);
	}
	if (CardView==1)
	{
		const TArray<FString> Columns=Pitcher ? TArray<FString>{"G","GS","W","L","IP","K","BB","ERA","ERA+","FIP","WHIP","WAR"} :
			TArray<FString>{"G","PA","HR","RBI","AVG","OBP","SLG","OPS","OPS+","wRC+","WAR"};
		struct Entry { Obj Row; Obj Line; };
		TArray<Entry> All;
		for (auto Row : Rows(PlayerPage,"rows"))
			if (Row->HasField(Pitcher ? TEXT("pit") : TEXT("bat"))) All.Add({Row,Row->GetObjectField(Pitcher ? TEXT("pit") : TEXT("bat"))});
		for (auto Row : Rows(PlayerPage,"career"))
			if (Row->HasField(Pitcher ? TEXT("pit") : TEXT("bat"))) All.Add({Row,Row->GetObjectField(Pitcher ? TEXT("pit") : TEXT("bat"))});
		Range(All.Num(),9);
		TArray<Cell> Head={{"SEASON",1.5f},{"LEVEL",1.4f},{"CLUB",1}};
		for (const auto& K : Columns) Head.Add({K,K.Len()>=3 ? 1.1f : 0.9f});
		Add(V,Line(Head,-1),12);
		for (int I=Page*9; I<FMath::Min(All.Num(),(Page+1)*9); ++I)
		{
			auto Row=All[I].Row;
			const bool Career=Flag(Row,"career");
			TArray<Cell> Cells={{Career ? TEXT("Career") : Val(Row,"season"),1.5f,Career ? Gold : White},{Str(Row,"level"),1.4f,Dim},{Str(Row,"team"),1,Dim}};
			for (const auto& K : Columns) Cells.Add({FormatStat(All[I].Line,K),K.Len()>=3 ? 1.1f : 0.9f,K=="WAR" || K=="OPS+" || K=="ERA+" ? Gold : White});
			Add(V,Line(Cells,I,{},false,40));
		}
		if (All.IsEmpty()) Add(V,Line({{"No seasons played yet."}},0));
		Hint=TEXT("A season with two clubs has a row for each and one for both.   OPS+ and ERA+: 100 is the league average, each season against its own league.   WAR: wins above replacement.");
	}
	else
	{
		const TArray<FString> Columns=Pitcher ? TArray<FString>{"BF","IP","H","R","HR","BB","K","ERA","ERA+","WHIP","oAVG"} :
			TArray<FString>{"PA","AB","H","HR","RBI","BB","K","AVG","OBP","SLG","OPS","OPS+"};
		struct Entry { Obj Row; Obj Line; };
		TArray<Entry> All;
		for (auto Row : Rows(PlayerPage,"splits"))
			if (Row->HasField(Pitcher ? TEXT("pit") : TEXT("bat"))) All.Add({Row,Row->GetObjectField(Pitcher ? TEXT("pit") : TEXT("bat"))});
		Range(All.Num(),9);
		TArray<Cell> Head={{"SPLIT",3}};
		for (const auto& K : Columns) Head.Add({K,K.Len()>=3 ? 1.1f : 0.9f});
		Add(V,Line(Head,-1),12);
		for (int I=Page*9; I<FMath::Min(All.Num(),(Page+1)*9); ++I)
		{
			TArray<Cell> Cells={{Str(All[I].Row,"name"),3}};
			for (const auto& K : Columns) Cells.Add({FormatStat(All[I].Line,K),K.Len()>=3 ? 1.1f : 0.9f,K=="OPS+" || K=="ERA+" ? Gold : White});
			Add(V,Line(Cells,I,{},false,40));
		}
		if (All.IsEmpty()) Add(V,Line({{"No splits yet this season."}},0));
		Hint=TEXT("This regular season, against the league's average.   Home and away, by the other side's hand, by the game situation and by month.   Small samples swing widely.");
	}
}

void FBbOffice::Leaders(Stack V)
{
	Add(V,Heading(TEXT("League leaders"),Choices({"Batting","Pitching","Physical grades"},View)));
	const TArray<TArray<FString>> Keys={{"AVG","HR","RBI","OPS"},{"W","K","RA9","P"},{"Speed","BatSpeed","ArmSpeed","SpinCapacity"}};
	const TArray<TArray<FString>> Titles={{"BATTING AVERAGE","HOME RUNS","RUNS BATTED IN","ON-BASE + SLUGGING"},
		{"WINS","STRIKEOUTS","RUNS PER NINE","PITCHES THROWN"},{"SPEED","BAT SPEED","ARM SPEED","SPIN CAPACITY"}};
	for (int Row=0; Row<2; ++Row)
	{
		auto H=SNew(SHorizontalBox);
		for (int Col=0; Col<2; ++Col)
		{
			const int Idx=Row*2+Col;
			if (!Keys[View].IsValidIndex(Idx)) { Put(H,SNullWidget::NullWidget,1,16); continue; }
			auto Table=SNew(SVerticalBox);
			const FString K=Keys[View][Idx];
			Add(Table,BlockTitle(Titles[View][Idx],View==2 ? TEXT("GRADE") : K.ToUpper()));
			struct Entry {Obj P; double Value; FString Display;};
			TArray<Entry> Ranked;
			for (auto P : Players)
			{
				if (View==2)
				{
					if (!Flag(P,"active") || (K=="BatSpeed" && Flag(P,"pitcher")) ||
						((K=="ArmSpeed" || K=="SpinCapacity") && !Flag(P,"pitcher"))) continue;
					FString Number=Grade(P,K);
					Ranked.Add({P,FCString::Atod(*Number),Number});
				}
				else
				{
					auto S=Stat(P,0,View);
					if (!S || !S->HasField(K) || ((K=="AVG" || K=="OPS" || K=="RA9") && !Flag(S,"qualified"))) continue;
					Ranked.Add({P,RankValue(S,K),FormatStat(S,K)});
				}
			}
			Ranked.Sort([&](const Entry& A,const Entry& B){
				if (A.Value==B.Value) return Num(A.P,"id")<Num(B.P,"id");
				return K=="RA9" ? A.Value<B.Value : A.Value>B.Value;
			});
			for (int I=0; I<FMath::Min(5,Ranked.Num()); ++I)
			{
				auto P=Ranked[I].P;
				Add(Table,Line({{Int(I+1),0.5f,Dim},{Str(P,"name"),3,White,true},{Abbr(Num(P,"team")),1,Dim},
					{Ranked[I].Display,1,I ? White : Gold}},I,[this,P]{ShowPlayer(P);},I==0,46));
			}
			if (Ranked.IsEmpty()) Add(Table,Line({{"No qualifying players yet."}},0));
			Put(H,Table,1,Col ? 16 : 0,VAlign_Top);
		}
		Add(V,H,Row ? 18 : 0);
	}
	Hint=View==2 ? TEXT("Active players   /   Measured grades on the scouting scale") :
		TEXT("Rate leaders need 3.1 PA or 1 IP per team game.   Select any player to open his card.");
}

void FBbOffice::Card(Stack V)
{
	auto P=Player;
	FString Traits=Str(P,"traits");
	int TeamId=Num(P,"team");
	const FString Status=TeamId<0 ? TEXT("FREE AGENT") : Flag(P,"active") ? TEXT("ACTIVE") : TEXT("FARM");
	auto Tools=SNew(SHorizontalBox);
	Put(Tools,Label(Abbr(TeamId)+TEXT("    /    ")+Status+TEXT("    /    ")+Str(P,"role")+
		TEXT("    /    AGE  ")+Val(P,"age")+TEXT("    /    BATS & THROWS  ")+Str(P,"hands"),15,Mint));
	const TArray<FString> CardTabs={"Ratings","Seasons","Splits"};
	for (int I=0; I<CardTabs.Num(); ++I)
		Put(Tools,Button(CardTabs[I],[this,I]{ SetCardView(I); },I==CardView),0,I ? 4 : 24);
	Add(V,Heading(Str(P,"name"),Tools));
	if (CardView>0) { CardStats(V); return; }
	auto Facts=SNew(SHorizontalBox);
	Put(Facts,Metric(TEXT("LINEUP"),Str(P,"slot"),White,18),1);
	Put(Facts,Metric(TEXT("TRAITS"),Traits.IsEmpty() ? TEXT("None") : Traits,White,18),1,10);
	Put(Facts,Metric(TeamId<0 ? TEXT("ASK") : TEXT("SALARY"),Money(Num(P,TeamId<0 ? "ask" : "salary")),Gold,18),0.8f,10);
	Put(Facts,Metric(TEXT("CONTRACT"),Deal(P),White,18),1,10);
	Add(V,Facts);
	auto Grades=Rows(P,"grades");
	auto Grid=SNew(SHorizontalBox);
	for (int Col=0; Col<3; ++Col)
	{
		auto Table=SNew(SVerticalBox);
		Add(Table,Line({{"ATTRIBUTE",1.45f},{"NOW",1.13f},{"POTENTIAL",1.13f}},-1));
		for (int I=Col*12; I<FMath::Min(Grades.Num(),(Col+1)*12); ++I)
		{
			auto G=Grades[I];
			Add(Table,Line({{FName::NameToDisplayString(Str(G,"name"),false),1.45f,White},{Str(G,"now"),1.13f,Mint},
				{Str(G,"peak"),1.13f,Dim}},I,{},false,34));
		}
		Put(Grid,Table,1,Col ? 10 : 0,VAlign_Top);
	}
	Add(V,Grid,16);
	const bool Pitcher=Flag(P,"pitcher");
	const int Period=Flag(P,"active") || TeamId<0 ? 0 : 1;
	if (auto S=Stat(P,Period,Pitcher ? 1 : 0))
	{
		const TArray<FString> Keys=Pitcher ? TArray<FString>{"G","W","L","IP","K","BB","RA9"} :
			TArray<FString>{"G","PA","H","HR","RBI","AVG","OPS"};
		TArray<Cell> Cells={{Period ? "FARM" : "SEASON",1,Mint}};
		for (auto K : Keys) Cells.Add({K+TEXT("   ")+FormatStat(S,K)});
		Add(V,Line(Cells,0,{},false,40),10);
	}
	if (auto Adv=Stat(P,Period,Pitcher ? 4 : 3))
	{
		const TArray<FString> Keys=Pitcher ? TArray<FString>{"ERA","ERA+","FIP","WHIP","K/9","WAR"} :
			TArray<FString>{"OPS+","wRC+","wOBA","BsR","WAR"};
		TArray<Cell> Cells={{Period ? "FARM +" : "SEASON +",1,Mint}};
		for (auto K : Keys) Cells.Add({K+TEXT("   ")+FormatStat(Adv,K)});
		Add(V,Line(Cells,1,{},false,38),2);
	}
	Hint=TEXT("Scouting grades   /   50 is average.   Ranges show uncertainty.   Measured grades are exact.   Potential estimates can fall below current grades.");
}

void FBbOffice::Schedule(Stack V)
{
	Add(V,Heading(TEXT("Schedule  /  ")+Abbr(Club),Choices({"All games","Results","Upcoming","Farm"},View)));
	List Dates=Games.FilterByPredicate([this](Obj G){
		return InClub(G) && Flag(G,"farm")== (View==3) && (View!=1 || Flag(G,"final")) && (View!=2 || !Flag(G,"final"));
	});
	if (View==1) Algo::Reverse(Dates);
	Range(Dates.Num());
	Add(V,Line({{"DAY",0.8f},{"SITE",1},{"OPPONENT",3,Dim,true},{"STAGE",1.6f},{"RESULT",1.3f},{"SCORE",1.2f},{"INN",0.8f},{"",1.2f}},-1));
	for (int I=Page*PageSize; I<FMath::Min(Dates.Num(),(Page+1)*PageSize); ++I)
	{
		auto G=Dates[I];
		bool Home=Num(G,"home")==Club, Final=Flag(G,"final"), Today=Num(G,"day")==Num(Options,"nextDay");
		int For=Final ? Num(G,Home ? "homeRuns" : "awayRuns") : 0, Against=Final ? Num(G,Home ? "awayRuns" : "homeRuns") : 0;
		Action Open;
		if (Final) Open=[this,G]{ ShowBox(G); };
		Add(V,Line({{Val(G,"day"),0.8f,Today ? Mint : Dim},{Home ? "Home" : "Away",1},
			{Str(Teams[Opp(G)],"name"),3,White,true},{Flag(G,"post") ? "Playoffs" : View==3 ? "Farm" : "Regular",1.6f,Dim},
			{Final ? (For>Against ? "Win" : "Loss") : Today ? "Today" : "-",1.3f,Final && For<Against ? Coral : Mint},
			{Final ? Int(For)+TEXT(" - ")+Int(Against) : TEXT("-"),1.2f},{Final ? Val(G,"innings") : TEXT("-"),0.8f},
			{Final ? "Box  >" : "",1.2f,Gold}},I,Open,Today));
	}
	if (Dates.IsEmpty()) Add(V,Line({{"No games in this view."}},0));
	Hint=Abbr(Club)+TEXT(" score first   /   Select any completed game for the box score.");
}

void FBbOffice::BoxScore(Stack V)
{
	const auto Sides=Rows(Box,"sides");
	const FString Away=Abbr(Num(Game,"away")), Home=Abbr(Num(Game,"home"));
	Add(V,Heading(TEXT("Final  /  ")+Away+TEXT("   at   ")+Home,Label(TEXT("DAY  ")+Val(Game,"day"),16,Mint)));
	const int Innings=Num(Game,"innings");
	Range(Innings,12);
	TArray<Cell> Head={{"CLUB",1.8f}};
	for (int I=Page*12; I<FMath::Min(Innings,(Page+1)*12); ++I) Head.Add({Int(I+1)});
	Head.Append({{"R"},{"H"},{"LOB"}});
	Add(V,Line(Head,-1));
	auto Grid=SNew(SHorizontalBox);
	for (int Side=0; Side<2; ++Side)
	{
		auto TeamBox=Sides[Side];
		const auto& Scores=TeamBox->GetArrayField(TEXT("line"));
		TArray<Cell> RunLine={{Side ? Home : Away,1.8f,Mint}};
		for (int I=Page*12; I<FMath::Min(Innings,(Page+1)*12); ++I)
			RunLine.Add({Scores.IsValidIndex(I) ? Int(Scores[I]->AsNumber()) : TEXT("x")});
		RunLine.Append({{Val(TeamBox,"runs"),1,Gold},{Val(TeamBox,"hits")},{Val(TeamBox,"lob")}});
		Add(V,Line(RunLine,Side,{},false,38));
		auto Table=SNew(SVerticalBox);
		Add(Table,Line({{Side ? Home : Away,3.8f},{"POS"},{"AB"},{"R"},{"H"},{"RBI"},{"HR"},{"BB"},{"K"}},-1));
		int Index=0;
		for (auto B : Rows(TeamBox,"bat"))
		{
			TArray<Cell> Cells={{Str(B,"name"),3.8f},{Str(B,"pos"),1,Dim}};
			for (auto K : {"AB","R","H","RBI","HR","BB","K"}) Cells.Add({Val(B,K)});
			Add(Table,Line(Cells,Index++,{},false,37));
		}
		for (auto P : Rows(TeamBox,"pit")) Add(Table,BlockTitle(Str(P,"name"),Val(P,"pitches")+TEXT(" PITCHES")),6);
		Put(Grid,Table,1,Side ? 14 : 0);
	}
	Add(V,Grid,16);
	Hint=TEXT("Official game log   /   LOB   Runners left on base");
}

void FBbOffice::Contracts(Stack V)
{
	auto T=Team();
	Add(V,Heading(TEXT("Contracts  /  ")+Abbr(Club),Choices({"All deals","Expiring","Rookies"},View)));
	auto Summary=SNew(SHorizontalBox);
	Put(Summary,Metric(TEXT("HARD CAP"),Money(Num(Data,"cap"))),1);
	Put(Summary,Metric(TEXT("PAYROLL"),Money(Num(T,"payroll"))),1,12);
	Put(Summary,Metric(TEXT("INCLUDED DEAD MONEY"),Money(Num(T,"dead")),Gold),1,12);
	Put(Summary,Metric(TEXT("CAP ROOM"),Money(Num(T,"room")),Mint),1,12);
	Add(V,Summary);
	auto Deals=Players.FilterByPredicate([this](Obj P){
		if (Num(P,"team")!=Club) return false;
		if (View==1) return !Flag(P,"unclocked") && Num(P,"last")==Num(Data,"season");
		return View!=2 || Flag(P,"rookie");
	});
	Deals.StableSort([](Obj A,Obj B){return Num(A,"salary")>Num(B,"salary");});
	constexpr int PerPage=10;
	Range(Deals.Num(),PerPage);
	Add(V,Line({{"PLAYER",2.5f},{"POS"},{"AGE"},{"LEVEL"},{"DEAL",1.5f},{"FIRST"},{"LAST"},{"SALARY",1.3f},{"CAP SHARE",1.3f}},-1),16);
	for (int I=Page*PerPage; I<FMath::Min(Deals.Num(),(Page+1)*PerPage); ++I)
	{
		auto P=Deals[I];
		const int Pay=Num(P,"salary");
		Add(V,Line({{Str(P,"name"),2.5f},{Str(P,"role")},{Val(P,"age")},{Flag(P,"active") ? "Active" : "Farm"},
			{Flag(P,"unclocked") ? "Pre-debut" : Flag(P,"rookie") ? "Rookie" : "Standard",1.5f,Dim},
			{Val(P,"first")},{Flag(P,"unclocked") ? TEXT("Renews") : Val(P,"last")},{Money(Pay),1.3f,Mint},
			{FString::Printf(TEXT("%.1f%%"),100.*Pay/Num(Data,"cap")),1.3f}},I,[this,P]{ ShowPlayer(P); }));
	}
	if (Deals.IsEmpty()) Add(V,Line({{"No deals in this group."}},0));
	Hint=TEXT("First and last are season numbers.   Pre-debut deals renew each winter.   Select a name for the player card.");
}

void FBbOffice::History(Stack V)
{
	Add(V,Heading(TEXT("History"),Choices({"Awards","Champions","Records","Hall of Fame","League news","Club news"},View)));
	if (View>=4)
	{
		const auto& Items=(View==4 ? Data : Team())->GetArrayField(TEXT("news"));
		Range(Items.Num());
		Add(V,BlockTitle(View==4 ? TEXT("LEAGUE NEWS") : Str(Team(),"name").ToUpper()));
		for (int I=Page*PageSize; I<FMath::Min(Items.Num(),(Page+1)*PageSize); ++I)
			Add(V,Line({{Items[Items.Num()-1-I]->AsString()}},I));
		if (Items.IsEmpty()) Add(V,Line({{"No news yet."}},0));
		return;
	}
	static const TArray<FString> Types={"awards","history","records","hall"};
	static const TArray<TArray<Cell>> Headers={
		{{"SEASON"},{"AWARD",3,Dim,true},{"PLAYER",2.6f,Dim,true},{"CLUB"},{"SCORE"}},
		{{"SEASON"},{"CHAMPION",3,Dim,true},{"GAMES"},{"RUNS / TEAM GAME",2}},
		{{"SEASON"},{"RECORD",4,Dim,true},{"PLAYER",2,Dim,true},{"MARK"}},
		{{"INDUCTED"},{"PLAYER",3,Dim,true},{"SEASONS"},{"SCORE"}}
	};
	Add(V,Line(Headers[View],-1));
	auto Items=Rows(Data,Types[View]);
	if (View!=2) Items.StableSort([](Obj A,Obj B){return Num(A,"season")>Num(B,"season");});
	Range(Items.Num());
	for (int I=Page*PageSize; I<FMath::Min(Items.Num(),(Page+1)*PageSize); ++I)
	{
		auto A=Items[I];
		auto Cells=Headers[View];
		Cells[0].Text=Num(A,"season") ? Val(A,"season") : TEXT("Career");
		Cells[0].Tint=Dim;
		if (View==0 || View==3)
		{
			Cells.Last().Text=FString::Printf(TEXT("%+.1f"),A->GetNumberField(TEXT("score")));
			if (View==0)
			{
				Cells[1].Text=Str(A,"title");
				Cells[2].Text=Str(A,"name");
				Cells[3].Text=Abbr(Num(A,"team"));
			}
			else { Cells[1].Text=Str(A,"name"); Cells[2].Text=Val(A,"seasons"); }
		}
		else if (View==1)
		{
			Cells[1].Text=Str(A,"champion");
			Cells[2].Text=Val(A,"games");
			Cells[3].Text=FString::Printf(TEXT("%.2f"),A->GetNumberField(TEXT("runs")));
		}
		else
		{
			Cells[1].Text=Str(A,"title");
			Cells[2].Text=Str(A,"name");
			Cells[3].Text=Str(A,"value");
		}
		Cells[1].Tint=White;
		Cells.Last().Tint=Gold;
		Add(V,Line(Cells,I));
	}
	if (Items.IsEmpty()) Add(V,Line({{View==3 ? "No players inducted yet." : "History appears after the first offseason."}},0));
	Hint=TEXT("Completed seasons   /   Scores are in runs.   Gold Gloves use fielding runs at the awarded position.");
}

#if !UE_BUILD_SHIPPING
// Exercise the same button delegates as a mouse click. Keep the button alive
// until dispatch returns, since the callback can replace the entire page.
static TSharedPtr<SButton> FindLeagueButton(Widget Node, const FString& Caption, TSharedPtr<SButton> Parent={})
{
	if (Node->GetType()==TEXT("SButton")) Parent=StaticCastSharedRef<SButton>(Node);
	if (Parent && Node->GetType()==TEXT("STextBlock") &&
		StaticCastSharedRef<STextBlock>(Node)->GetText().ToString()==Caption) return Parent;
	FChildren* Children=Node->GetChildren();
	for (int I=0; Children && I<Children->Num(); ++I)
	{
		if (auto Found=FindLeagueButton(Children->GetChildAt(I),Caption,Parent)) return Found;
	}
	return nullptr;
}

// Explicitly opt in on a disposable save. The test drives real button
// delegates across worker responses, and ends by opening the day's game.
void FBbOffice::CheckManagement()
{
	if (FScreenshotRequest::IsScreenshotRequested()) return;
	if (++WaitFrames<(OfficeStep>=10 ? 3 : 8)) return;
	WaitFrames=0;
	auto Press=[this](FString Caption){
		auto B=FindLeagueButton(Content,Caption);
		if (!B || !B->IsEnabled()) return false;
		B->SimulateClick();
		return true;
	};
	auto AtBat=[this](int Slot){
		for (auto P : Players)
			if (Num(P,"team")==Viewer() && Flag(P,"active") && BattingOrder(P)==Slot) return Str(P,"name");
		return FString();
	};
	bool OK=false;
	auto CaptureClub=[](const TCHAR* Name) {
		FScreenshotRequest::RequestScreenshot(FPaths::Combine(FPaths::ProjectSavedDir(),TEXT("LeagueShots"),Name),true,false);
	};
	switch (OfficeStep++)
	{
	case 0: OK=Writable() && Press("MOVES") && Press("vs right") && Press(AtBat(1)) && Press(AtBat(2)) && Press("Swap slots"); break;
	case 1: OK=Press("TRADES") && Press(AtBat(1)) && Press("Shop player"); break;
	case 2: OK=Feedback && Feedback->HasField(TEXT("offers")) && Press("DRAFT") && Press(Str(Rows(Data,"prospects")[0],"name")); break;
	case 3: OK=Press("My board") && Press("SETTINGS") && Press("Save a copy"); break;
	case 4: OK=Press("HUB") && Press("Sim day"); break;
	case 5: OK=Press("Play in 3D"); break;
	case 6:
		OK=Screen=="Hub" && Num(Data,"day")==2 && Writable();
		FPlatformMisc::RequestExitWithStatus(false,OK ? 0 : 1);
		break;
	// -BbClubCheck on a disposable league with a game today for the next club.
	case 10: OK=Writable() && Club==Viewer() && Press(">") && Club!=Viewer(); break;
	case 11: CaptureClub(TEXT("browse.png")); OK=true; break;
	case 12: OK=Press("Make this my club") && ConfirmClub && Club!=Viewer(); break;
	case 13: CaptureClub(TEXT("confirm.png")); OK=true; break;
	case 14: OK=Press("Cancel") && Club!=Viewer() && Press("Make this my club") && Press("Confirm switch"); break;
	case 15: CaptureClub(TEXT("switched.png")); OK=Club==Viewer() && Partner!=Viewer(); break;
	case 16: OK=Press("Play in 3D"); break;
	}
	UE_LOG(LogTemp, Display, TEXT("BB_OFFICE_CHECK step %d %s"),OfficeStep,OK ? TEXT("passed") : TEXT("failed"));
	if (!OK) FPlatformMisc::RequestExitWithStatus(false,1);
}

// client/league.sh roster -BbLeagueCheck on the sample. The box score completes
// on a worker, so Tick resumes the second part after the response arrives.
bool FBbOffice::CheckNavigation()
{
	auto Press=[this](const FString& Name)
	{
		auto Control=FindLeagueButton(Content,Name);
		if (!Control)
		{
			UE_LOG(LogTemp, Error, TEXT("No button '%s' on %s"),*Name,*Screen);
			return false;
		}
		Control->SimulateClick();
		return true;
	};
	if (Game)
	{
		return Box && Rows(Box,"sides").Num()==2 && Press("Back") && !Detail() &&
			Screen=="Schedule" && View==1 && Press("HUB") && Screen=="Hub";
	}
	const int Viewer=Num(Data,"viewer");
	const auto* Leadoff=Players.FindByPredicate([Viewer](Obj P){return Num(P,"team")==Viewer && !Flag(P,"active") && BattingOrder(P)==1;});
	return Screen=="Roster" && Press("Next") && Page==1 && Key(EKeys::PageUp) && Page==0 &&
		Press("Farm") && View==1 && Leadoff && Press(Str(*Leadoff,"name")) && Player && !Flag(Player,"active") &&
		Press("Back") && !Detail() && View==1 && Press(">") && Club!=Viewer &&
		Num(Data,"viewer")==Viewer && Press("My club") && Club==Viewer &&
		Press("STATS") && Press("OPS") && SortKey=="OPS" && !Ascending &&
		Press("OPS") && Ascending && Press("Pitching") && SortKey=="K" &&
		Press(TEXT("Only ")+Abbr(Club)) && ClubOnly && Press("SCHEDULE") && Press("Results") &&
		Press("Box  >") && Pending.IsValid();
}
#endif
