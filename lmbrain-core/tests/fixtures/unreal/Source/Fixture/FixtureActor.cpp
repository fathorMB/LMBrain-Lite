#include "FixtureActor.h"

AFixtureActor::AFixtureActor()
{
	PrimaryActorTick.bCanEverTick = true;
}

void AFixtureActor::OpenDoor(float Speed)
{
	Angle += Speed;
}

void AFixtureActor::OnDoorOpened_Implementation()
{
	Angle = 90.f;
}

void AFixtureActor::ServerRing_Implementation(int32 Count)
{
	Angle += Count;
}

bool AFixtureActor::ServerRing_Validate(int32 Count)
{
	return Count > 0;
}

void AFixtureActor::HandleHit(AActor* Other)
{
	Angle = 0.f;
}

float AFixtureActor::GetDoorAngle() const
{
	return Angle;
}

void AFixtureActor::BeginPlay()
{
	Super::BeginPlay();
}

void AFixtureActor::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
}

void AFixtureActor::HandleOverlap(AActor* Other)
{
	Angle = 1.f;
}

void AFixtureActor::OnRep_Angle()
{
	Angle = Angle * 2.f;
}

void AFixtureActor::Unused()
{
	Angle = -1.f;
}

static int Helper()
{
	return 1;
}
