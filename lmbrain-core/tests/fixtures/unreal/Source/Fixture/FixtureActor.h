#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "FixtureActor.generated.h"

UCLASS()
class FIXTURE_API AFixtureActor : public AActor
{
	GENERATED_BODY()

public:
	AFixtureActor();

	// Blueprints call this function.
	UFUNCTION(BlueprintCallable, Category = "Fixture")
	void OpenDoor(float Speed);

	// Blueprints implement this event, and C++ gives the default.
	UFUNCTION(BlueprintNativeEvent)
	void OnDoorOpened();

	// The server runs this function for a client.
	UFUNCTION(Server, Reliable, WithValidation)
	void ServerRing(int32 Count);

	// A delegate binds this function by name.
	UFUNCTION()
	void HandleHit(AActor* Other);

	UFUNCTION(BlueprintPure, meta = (DisplayName = "Door Angle"))
	float GetDoorAngle() const;

protected:
	virtual void BeginPlay() override;

	// A delegate binds this protected function.
	UFUNCTION()
	void HandleOverlap(AActor* Other);

public:
	virtual void Tick(float DeltaSeconds) override;

private:
	// The engine calls this function after replication of Angle.
	UFUNCTION()
	void OnRep_Angle();

	/* A comment with UFUNCTION(BlueprintCallable) is not a macro. */
	// Nothing calls this function.
	void Unused();

	float Angle = 0.f;
};
