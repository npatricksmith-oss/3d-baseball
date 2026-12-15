#pragma once

#include "CoreMinimal.h"
#include "Blueprint/UserWidget.h"
#include "BbLeagueWidget.generated.h"

class FBbOffice;

/** Front office for -BbLeague=. Owns the save session for the life of the screen. */
UCLASS()
class UBbLeagueWidget : public UUserWidget
{
	GENERATED_BODY()

protected:
	virtual TSharedRef<SWidget> RebuildWidget() override;
	virtual void NativeTick(const FGeometry& Geometry, float DeltaTime) override;
	virtual FReply NativeOnPreviewKeyDown(const FGeometry& Geometry, const FKeyEvent& Event) override;
	virtual void ReleaseSlateResources(bool bReleaseChildren) override;

private:
	TSharedPtr<FBbOffice> Office;
};
