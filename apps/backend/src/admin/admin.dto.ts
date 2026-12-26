import {
  IsBoolean,
  IsEnum,
  IsInt,
  IsOptional,
  IsString,
  IsUrl,
  Matches,
  Max,
  Min,
  MinLength,
} from "class-validator";
import { ModLoader, UpdateChannel } from "../firebase/firestore.types";

export class CreateModpackDto {
  @IsString()
  @Matches(/^[a-z0-9][a-z0-9_-]{1,63}$/)
  slug!: string;

  @IsString()
  @MinLength(2)
  name!: string;

  @IsString()
  description!: string;

  @IsOptional()
  @IsUrl()
  thumbnail?: string;

  @IsOptional()
  @IsString()
  bannerUrl?: string;
}

export class CreateVersionDto {
  @IsString()
  modpackId!: string;

  @IsString()
  @MinLength(1)
  version!: string;

  @IsString()
  @MinLength(1)
  minecraftVersion!: string;

  @IsEnum(ModLoader)
  loaderType!: ModLoader;

  @IsString()
  loaderVersion!: string;

  @IsInt()
  @Min(8)
  @Max(25)
  requiredJavaMajor: number = 17;

  @IsString()
  changelog: string = "";
}

export class AddVersionFileDto {
  @IsString()
  @Matches(/^(?!\/)(?!.*\.\.)[a-zA-Z0-9._/-]+$/)
  path!: string;

  @IsString()
  @Matches(/^[a-fA-F0-9]{64}$/)
  sha256!: string;

  @IsInt()
  @Min(1)
  sizeBytes!: number;

  @IsString()
  storageKey!: string;

  @IsUrl()
  downloadUrl!: string;

  @IsBoolean()
  required: boolean = true;
}

export class CreateNewsDto {
  @IsString()
  @MinLength(2)
  title!: string;

  @IsString()
  @MinLength(2)
  body!: string;

  @IsOptional()
  @IsUrl()
  imageUrl?: string;

  @IsBoolean()
  pinned: boolean = false;

  @IsBoolean()
  publishNow: boolean = true;
}

export class CreateLauncherReleaseDto {
  @IsString()
  @MinLength(1)
  version!: string;

  @IsEnum(UpdateChannel)
  channel: UpdateChannel = UpdateChannel.STABLE;

  @IsString()
  releaseNotes!: string;

  @IsUrl()
  installerUrl!: string;

  @IsString()
  @MinLength(16)
  signature!: string;

  @IsBoolean()
  mandatory: boolean = false;
}

export class AddWhitelistDto {
  @IsString()
  @Matches(/^[A-Za-z0-9_]{3,16}$/)
  username!: string;

  @IsOptional()
  @IsString()
  notes?: string;
}
